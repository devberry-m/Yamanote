//! Screenshot (PNG) and 60 fps MP4 video + game audio recording (`ffmpeg`).
//!
//! Gameplay never blocks on disk I/O or video encoding: the window thread only copies `RGB24` frame buffers
//! and stereo PCM samples into bounded queues, while background worker threads write PNGs, pipe raw video to
//! `ffmpeg` (`libx264`), write synchronized stereo WAV audio, and mux the finished `.mp4`.
use crate::{
    settings::{self, Id},
    Result,
};
use sdl3::{
    pixels::PixelFormat,
    surface::Surface,
    sys::{
        pixels::SDL_PIXELFORMAT_RGB24,
        surface::SDL_SavePNG,
        time::{SDL_DateTime, SDL_GetCurrentTime, SDL_TimeToDateTime},
    },
};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use zakuro_core::AUDIO_SAMPLE_RATE;

const VIDEO_FPS: u64 = 60;
const MAX_VIDEO_SLOTS: usize = 8;
const SOUND_BUFFER_SECONDS: usize = 4;

struct VideoFrame {
    rgb: Vec<u8>,
    w: u32,
    h: u32,
    times: u32,
}

struct Shared {
    frames: VecDeque<VideoFrame>,
    sound: VecDeque<i16>,
    sound_room: usize,
    sound_skip: usize,
    sound_total: i64,
    ending: bool,
    failed: bool,
}

struct ActiveVideo {
    start: Instant,
    given: u64,
    target: (u32, u32),
    sound_rate: i64,
    resample_pos: f64,
    last_pair: Option<[i16; 2]>,
    shared: Arc<Mutex<Shared>>,
    recording: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}

#[derive(Clone)]
struct Toast {
    text: String,
}

pub struct Capture {
    folder: PathBuf,
    shot_wanted: bool,
    video_wanted: Option<(u32, u32, f64)>,
    shot_worker: Option<JoinHandle<()>>,
    video: Option<ActiveVideo>,
    toasts: Arc<Mutex<VecDeque<Toast>>>,
    last_stamp: String,
    next_index: u32,
}

impl Capture {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            shot_wanted: false,
            video_wanted: None,
            shot_worker: None,
            video: None,
            toasts: Arc::new(Mutex::new(VecDeque::new())),
            last_stamp: String::new(),
            next_index: 1,
        }
    }

    pub fn request_screenshot(&mut self) {
        self.shot_wanted = true;
    }

    pub fn toggle_video(&mut self, window_size: (u32, u32), queued_audio_secs: f64) {
        if self.is_recording() {
            self.stop_video();
        } else {
            self.video_wanted = Some((window_size.0, window_size.1, queued_audio_secs));
        }
    }

    pub fn is_recording(&self) -> bool {
        self.video
            .as_ref()
            .is_some_and(|v| v.recording.load(Ordering::Relaxed))
    }

    pub fn recording_seconds(&self) -> Option<u64> {
        let v = self.video.as_ref()?;
        v.recording
            .load(Ordering::Relaxed)
            .then(|| v.start.elapsed().as_secs())
    }

    /// True when `Window::paint` should read back the rendered canvas this frame.
    pub fn needs_frame(&self) -> bool {
        if self.shot_wanted || self.video_wanted.is_some() {
            return true;
        }
        let Some(v) = &self.video else {
            return false;
        };
        if !v.recording.load(Ordering::Relaxed) {
            return false;
        }
        let due = (v.start.elapsed().as_secs_f64() * VIDEO_FPS as f64) as i64 + 1 - v.given as i64;
        due > 0
    }

    /// Drains the latest status toast (`"Saved captures/..."` or error message), if any.
    pub fn take_toast(&mut self) -> Option<String> {
        if let Some(v) = &self.video {
            if !v.recording.load(Ordering::Relaxed) {
                if let Some(done) = self.video.take() {
                    let _ = done.worker.join();
                }
            }
        }
        self.toasts
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front().map(|t| t.text))
    }

    fn say(&self, text: impl Into<String>) {
        if let Ok(mut q) = self.toasts.lock() {
            q.push_back(Toast { text: text.into() });
        }
    }

    /// Pads silence while the game is paused in the options overlay so wall-clock video & audio stay aligned.
    pub fn tick_paused(&mut self) {
        if let Some(v) = &self.video {
            if v.recording.load(Ordering::Relaxed) {
                let secs = v.start.elapsed().as_secs_f64();
                fill_silence(&v.shared, secs, v.sound_rate, false);
            }
        }
    }

    /// Pushes stereo game audio samples, resampling by `1 / speed` when fast-forward is active so
    /// recorded audio matches real wall-clock video duration and pitch.
    pub fn push_sound(&mut self, samples: &[[i16; 2]], speed: f32) {
        let Some(v) = &mut self.video else {
            return;
        };
        if !v.recording.load(Ordering::Relaxed) || samples.is_empty() {
            return;
        }
        let mut out_buf: Vec<[i16; 2]> = Vec::new();
        let pairs: &[[i16; 2]] = if (speed - 1.0).abs() <= 1e-3 {
            v.resample_pos = 0.0;
            v.last_pair = samples.last().copied();
            samples
        } else {
            resample_stereo(
                samples,
                speed.max(0.25) as f64,
                &mut v.resample_pos,
                &mut v.last_pair,
                &mut out_buf,
            );
            &out_buf
        };
        if pairs.is_empty() {
            return;
        }
        let secs = v.start.elapsed().as_secs_f64();
        let Ok(mut sh) = v.shared.lock() else {
            return;
        };
        let mut slice = pairs;
        if sh.sound_skip >= slice.len() {
            sh.sound_skip -= slice.len();
            return;
        } else if sh.sound_skip > 0 {
            slice = &slice[sh.sound_skip..];
            sh.sound_skip = 0;
        }
        let count = slice.len();
        let ahead = sh.sound_total + count as i64 - (secs * v.sound_rate as f64) as i64;
        let free_pairs = (sh.sound_room.saturating_sub(sh.sound.len())) / 2;
        if count > free_pairs || ahead > v.sound_rate / 4 {
            return;
        }
        for &[l, r] in slice {
            sh.sound.push_back(l);
            sh.sound.push_back(r);
        }
        sh.sound_total += count as i64;
    }

    /// Converts and enqueues an SDL canvas readback surface for screenshot and/or MP4 video capture.
    pub fn submit_canvas(&mut self, surface: &Surface) {
        let Ok(fmt) = PixelFormat::try_from(SDL_PIXELFORMAT_RGB24) else {
            return;
        };
        let Ok(rgb_surf) = surface.convert_format(fmt) else {
            return;
        };
        let (w, h) = (rgb_surf.width(), rgb_surf.height());
        let pitch = rgb_surf.pitch() as usize;
        let row_bytes = w as usize * 3;
        let mut rgb = vec![0u8; row_bytes * h as usize];
        rgb_surf.with_lock(|src| {
            for y in 0..h as usize {
                let s = y * pitch;
                let d = y * row_bytes;
                if s + row_bytes <= src.len() {
                    rgb[d..d + row_bytes].copy_from_slice(&src[s..s + row_bytes]);
                }
            }
        });
        if let Some((win_w, win_h, queued_secs)) = self.video_wanted.take() {
            self.start_video((win_w.max(w), win_h.max(h)), queued_secs);
        }
        let want_shot = std::mem::take(&mut self.shot_wanted);
        let want_vid = self.is_recording();
        match (want_shot, want_vid) {
            (true, true) => {
                self.spawn_screenshot(rgb.clone(), w, h);
                self.enqueue_video_frame(rgb, w, h);
            }
            (true, false) => self.spawn_screenshot(rgb, w, h),
            (false, true) => self.enqueue_video_frame(rgb, w, h),
            (false, false) => (),
        }
    }

    fn next_stem(&mut self) -> Result<(PathBuf, String)> {
        fs::create_dir_all(&self.folder)?;
        let stamp = current_timestamp();
        if stamp != self.last_stamp {
            self.last_stamp = stamp.clone();
            self.next_index = 1;
        }
        for i in self.next_index..10_000 {
            let base = if i == 1 {
                format!("yamanote-{stamp}")
            } else {
                format!("yamanote-{stamp}_{i}")
            };
            let taken = [".png", ".mp4", ".part.mkv", ".part.wav"]
                .iter()
                .any(|ext| self.folder.join(format!("{base}{ext}")).exists());
            if !taken {
                self.next_index = i + 1;
                return Ok((self.folder.join(&base), base));
            }
        }
        let base = format!("yamanote-{stamp}_9999");
        Ok((self.folder.join(&base), base))
    }

    fn spawn_screenshot(&mut self, rgb: Vec<u8>, w: u32, h: u32) {
        if let Some(prev) = self.shot_worker.take() {
            let _ = prev.join();
        }
        let (stem, label) = match self.next_stem() {
            Ok(pair) => pair,
            Err(e) => {
                self.say(format!("Could not save screenshot: {e}"));
                return;
            }
        };
        let path = stem.with_extension("png");
        let target = match settings::get(Id::ScreenshotSize) {
            1 => (1920, 1080),
            _ => (w, h),
        };
        let toasts = Arc::clone(&self.toasts);
        self.shot_worker = Some(thread::spawn(move || {
            let (out_rgb, tw, th) = if target == (w, h) {
                (rgb, w, h)
            } else {
                (
                    fit_rgb24(&rgb, w, h, target.0, target.1),
                    target.0,
                    target.1,
                )
            };
            let msg = match save_png_rgb24(&path, out_rgb, tw, th) {
                Ok(()) => format!("Saved captures/{label}.png"),
                Err(e) => format!("Could not save screenshot: {e}"),
            };
            if let Ok(mut q) = toasts.lock() {
                q.push_back(Toast { text: msg });
            }
        }));
    }

    fn start_video(&mut self, (win_w, win_h): (u32, u32), queued_audio_secs: f64) {
        if let Some(prev) = self.video.take() {
            let _ = prev.worker.join();
        }
        if !has_ffmpeg() {
            self.say("Recording requires ffmpeg installed on PATH");
            return;
        }
        let target = video_target_size(win_w, win_h, settings::get(Id::VideoSize));
        let (stem, label) = match self.next_stem() {
            Ok(pair) => pair,
            Err(e) => {
                self.say(format!("Could not start video: {e}"));
                return;
            }
        };
        let sound_rate = AUDIO_SAMPLE_RATE.round() as i64;
        let sound_room = sound_rate as usize * SOUND_BUFFER_SECONDS * 2;
        let sound_skip = (queued_audio_secs.clamp(0.0, 0.25) * sound_rate as f64) as usize;
        let shared = Arc::new(Mutex::new(Shared {
            frames: VecDeque::with_capacity(MAX_VIDEO_SLOTS),
            sound: VecDeque::with_capacity(sound_room),
            sound_room,
            sound_skip,
            sound_total: 0,
            ending: false,
            failed: false,
        }));
        let recording = Arc::new(AtomicBool::new(true));
        let sh_worker = Arc::clone(&shared);
        let rec_worker = Arc::clone(&recording);
        let toasts = Arc::clone(&self.toasts);
        let worker = thread::spawn(move || {
            let ok = run_video_worker(&stem, target, sound_rate as u32, &sh_worker);
            rec_worker.store(false, Ordering::Relaxed);
            if !ok {
                if let Ok(mut sh) = sh_worker.lock() {
                    sh.failed = true;
                }
            }
            let msg = if ok {
                format!("Saved captures/{label}.mp4")
            } else {
                "Could not save video recording".to_string()
            };
            if let Ok(mut q) = toasts.lock() {
                q.push_back(Toast { text: msg });
            }
        });
        self.video = Some(ActiveVideo {
            start: Instant::now(),
            given: 0,
            target,
            sound_rate,
            resample_pos: 0.0,
            last_pair: None,
            shared,
            recording,
            worker,
        });
        self.say(format!(
            "Recording {}x{} MP4 (press F10 or O to stop)",
            target.0, target.1
        ));
    }

    fn enqueue_video_frame(&mut self, rgb: Vec<u8>, w: u32, h: u32) {
        let Some(v) = &mut self.video else {
            return;
        };
        if !v.recording.load(Ordering::Relaxed) {
            return;
        }
        let secs = v.start.elapsed().as_secs_f64();
        fill_silence(&v.shared, secs, v.sound_rate, false);
        let due = (secs * VIDEO_FPS as f64) as i64 + 1 - v.given as i64;
        if due <= 0 {
            return;
        }
        let mut stop_now = false;
        if let Ok(mut sh) = v.shared.lock() {
            if sh.failed {
                stop_now = true;
            } else if sh.frames.len() < MAX_VIDEO_SLOTS {
                sh.frames.push_back(VideoFrame {
                    rgb,
                    w,
                    h,
                    times: due as u32,
                });
                v.given += due as u64;
            }
        }
        if stop_now {
            self.stop_video();
        }
    }

    pub fn stop_video(&mut self) {
        let Some(v) = &self.video else {
            return;
        };
        if !v.recording.swap(false, Ordering::Relaxed) {
            return;
        }
        let total_secs = v.given as f64 / VIDEO_FPS as f64;
        fill_silence(&v.shared, total_secs, v.sound_rate, true);
        if let Ok(mut sh) = v.shared.lock() {
            sh.ending = true;
        }
        let _ = v.target;
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop_video();
        if let Some(v) = self.video.take() {
            let _ = v.worker.join();
        }
        if let Some(s) = self.shot_worker.take() {
            let _ = s.join();
        }
    }
}

fn video_target_size(win_w: u32, win_h: u32, choice: usize) -> (u32, u32) {
    match choice {
        1 => (1280, 720),
        2 => (1920, 1080),
        _ => (
            (win_w.clamp(320, 3840) & !1).max(2),
            (win_h.clamp(240, 2160) & !1).max(2),
        ),
    }
}

fn has_ffmpeg() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        Command::new("ffmpeg")
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

fn fill_silence(shared: &Arc<Mutex<Shared>>, seconds: f64, sound_rate: i64, all: bool) {
    let Ok(mut sh) = shared.lock() else {
        return;
    };
    let behind = (seconds * sound_rate as f64) as i64 - sh.sound_total;
    let add = if all {
        behind
    } else if behind > sound_rate * 2 / 5 {
        behind - sound_rate * 3 / 20
    } else {
        0
    };
    if add <= 0 {
        return;
    }
    let free_pairs = (sh.sound_room.saturating_sub(sh.sound.len())) / 2;
    let count = (add as usize).min(free_pairs);
    for _ in 0..count {
        sh.sound.push_back(0);
        sh.sound.push_back(0);
    }
    sh.sound_total += count as i64;
}

/// Linearly resamples stereo frames by `speed` (`output_len ~ input_len / speed`).
fn resample_stereo(
    input: &[[i16; 2]],
    speed: f64,
    pos: &mut f64,
    last_pair: &mut Option<[i16; 2]>,
    out: &mut Vec<[i16; 2]>,
) {
    out.clear();
    if input.is_empty() {
        return;
    }
    let prev = last_pair.unwrap_or(input[0]);
    let sample_at = |idx: isize| -> [i16; 2] {
        if idx < 0 {
            prev
        } else {
            input[(idx as usize).min(input.len() - 1)]
        }
    };
    let mut at = *pos;
    let len = input.len() as f64;
    while at < len {
        let base = at.floor() as isize;
        let frac = (at - at.floor()) as f32;
        let a = sample_at(base - 1);
        let b = sample_at(base);
        let lerp = |x: i16, y: i16| (x as f32 + (y as f32 - x as f32) * frac).round() as i16;
        out.push([lerp(a[0], b[0]), lerp(a[1], b[1])]);
        at += speed;
    }
    *pos = (at - len).max(0.0);
    *last_pair = input.last().copied();
}

pub fn save_png_rgb24(path: &Path, mut rgb: Vec<u8>, w: u32, h: u32) -> Result<()> {
    let fmt = PixelFormat::try_from(SDL_PIXELFORMAT_RGB24)?;
    let surf = Surface::from_data(&mut rgb, w, h, w * 3, fmt)?;
    let c_path = std::ffi::CString::new(path.to_string_lossy().as_bytes())?;
    let ok = unsafe { SDL_SavePNG(surf.raw(), c_path.as_ptr()) };
    if !ok {
        return Err(sdl3::get_error().into());
    }
    Ok(())
}

/// Aspect-preserving bilinear resize of tightly-packed `RGB24` into `(dst_w, dst_h)` with black bars if needed.
pub fn fit_rgb24(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    if src_w == dst_w && src_h == dst_h {
        return src.to_vec();
    }
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 3];
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return out;
    }
    let mut fit_w = dst_w;
    let mut fit_h = ((fit_w as u64 * src_h as u64) / src_w as u64) as u32;
    if fit_h > dst_h {
        fit_h = dst_h;
        fit_w = ((fit_h as u64 * src_w as u64) / src_h as u64) as u32;
    }
    if dst_w.saturating_sub(fit_w) <= 2 && dst_h.saturating_sub(fit_h) <= 2 {
        fit_w = dst_w;
        fit_h = dst_h;
    }
    let (fit_w, fit_h) = (fit_w.max(1), fit_h.max(1));
    let off_x = ((dst_w - fit_w) / 2) as usize;
    let off_y = ((dst_h - fit_h) / 2) as usize;
    let (sw, sh) = (src_w as usize, src_h as usize);
    let dw = dst_w as usize;
    for y in 0..fit_h as usize {
        let fy = ((y as f32 + 0.5) * sh as f32 / fit_h as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = fy as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = ((fy - y0 as f32) * 256.0) as u32;
        let dst_row = (off_y + y) * dw * 3;
        for x in 0..fit_w as usize {
            let fx =
                ((x as f32 + 0.5) * sw as f32 / fit_w as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = fx as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = ((fx - x0 as f32) * 256.0) as u32;
            let p00 = (y0 * sw + x0) * 3;
            let p10 = (y0 * sw + x1) * 3;
            let p01 = (y1 * sw + x0) * 3;
            let p11 = (y1 * sw + x1) * 3;
            let d = dst_row + (off_x + x) * 3;
            for c in 0..3 {
                let top = src[p00 + c] as u32 * (256 - wx) + src[p10 + c] as u32 * wx;
                let bot = src[p01 + c] as u32 * (256 - wx) + src[p11 + c] as u32 * wx;
                out[d + c] = ((top * (256 - wy) + bot * wy + 32768) >> 16) as u8;
            }
        }
    }
    out
}

fn write_wav_header(f: &mut File, sample_rate: u32, pcm_bytes: u64) -> std::io::Result<()> {
    let data_len = pcm_bytes.min(u32::MAX as u64 - 36) as u32;
    let riff_len = 36u32.saturating_add(data_len);
    f.seek(SeekFrom::Start(0))?;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&riff_len.to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&2u16.to_le_bytes());
    h[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    h[28..32].copy_from_slice(&(sample_rate * 4).to_le_bytes());
    h[32..34].copy_from_slice(&4u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_len.to_le_bytes());
    f.write_all(&h)
}

fn drain_sound(shared: &Arc<Mutex<Shared>>, wav: &mut File, chunk: &mut Vec<u8>) -> Option<u64> {
    let mut wrote = 0u64;
    loop {
        chunk.clear();
        if let Ok(mut sh) = shared.lock() {
            let n = sh.sound.len().min(4096);
            chunk.reserve(n * 2);
            for _ in 0..n {
                if let Some(s) = sh.sound.pop_front() {
                    chunk.extend_from_slice(&s.to_le_bytes());
                }
            }
        }
        if chunk.is_empty() {
            return Some(wrote);
        }
        if wav.write_all(chunk).is_err() {
            return None;
        }
        wrote += chunk.len() as u64;
    }
}

fn run_video_worker(
    stem: &Path,
    (tw, th): (u32, u32),
    sound_rate: u32,
    shared: &Arc<Mutex<Shared>>,
) -> bool {
    let part_mkv = PathBuf::from(format!("{}.part.mkv", stem.display()));
    let part_wav = PathBuf::from(format!("{}.part.wav", stem.display()));
    let final_mp4 = stem.with_extension("mp4");

    let Ok(mut wav) = File::create(&part_wav) else {
        return false;
    };
    if write_wav_header(&mut wav, sound_rate, 0).is_err() {
        let _ = fs::remove_file(&part_wav);
        return false;
    }
    let size_arg = format!("{tw}x{th}");
    let fps_arg = VIDEO_FPS.to_string();
    let Ok(mut enc) = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgb24",
            "-video_size",
            &size_arg,
            "-framerate",
            &fps_arg,
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&part_mkv)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        let _ = fs::remove_file(&part_wav);
        return false;
    };
    let Some(mut stdin) = enc.stdin.take() else {
        let _ = enc.kill();
        let _ = enc.wait();
        let _ = fs::remove_file(&part_wav);
        return false;
    };

    let mut pcm_bytes = 0u64;
    let mut sound_chunk = Vec::with_capacity(8192);
    let mut good = true;

    while good {
        match drain_sound(shared, &mut wav, &mut sound_chunk) {
            Some(b) => pcm_bytes += b,
            None => {
                good = false;
                break;
            }
        }
        let (next, ending) = match shared.lock() {
            Ok(mut sh) => (sh.frames.pop_front(), sh.ending),
            Err(_) => break,
        };
        let Some(frame) = next else {
            if ending {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(2));
            continue;
        };
        let pixels = if (frame.w, frame.h) == (tw, th) {
            frame.rgb
        } else {
            fit_rgb24(&frame.rgb, frame.w, frame.h, tw, th)
        };
        for _ in 0..frame.times {
            if stdin.write_all(&pixels).is_err() {
                good = false;
                break;
            }
        }
    }

    if good {
        if let Some(b) = drain_sound(shared, &mut wav, &mut sound_chunk) {
            pcm_bytes += b;
        } else {
            good = false;
        }
    }
    if write_wav_header(&mut wav, sound_rate, pcm_bytes).is_err() || wav.flush().is_err() {
        good = false;
    }
    drop(wav);
    drop(stdin);
    if !enc.wait().is_ok_and(|s| s.success()) {
        good = false;
    }
    if !good {
        let _ = fs::remove_file(&part_mkv);
        let _ = fs::remove_file(&part_wav);
        return false;
    }

    let mux_ok = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&part_mkv)
        .args(["-ignore_length", "true", "-i"])
        .arg(&part_wav)
        .args([
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ])
        .arg(&final_mp4)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if mux_ok {
        let _ = fs::remove_file(&part_mkv);
        let _ = fs::remove_file(&part_wav);
    }
    mux_ok
}

fn current_timestamp() -> String {
    let mut ticks: i64 = 0;
    let mut dt = SDL_DateTime::default();
    let ok = unsafe { SDL_GetCurrentTime(&mut ticks) && SDL_TimeToDateTime(ticks, &mut dt, true) };
    if ok && dt.year >= 2000 {
        return format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
            dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second
        );
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc_timestamp(secs)
}

fn utc_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64 + 719_468;
    let rem = secs % 86_400;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_matches_wall_clock_ratios_and_fits_even_frames() {
        let input: Vec<[i16; 2]> = (0..1000)
            .map(|i| [(i * 20) as i16, -(i * 15) as i16])
            .collect();
        for speed in [1.25, 1.5, 1.75, 2.0, 3.0, 4.0] {
            let mut pos = 0.0;
            let mut last = None;
            let mut out = Vec::new();
            resample_stereo(&input, speed, &mut pos, &mut last, &mut out);
            let expected = (1000.0 / speed).round() as isize;
            assert!(
                (out.len() as isize - expected).abs() <= 1,
                "speed={speed} got={}",
                out.len()
            );
        }
        let src = vec![180u8; 321 * 241 * 3];
        let fitted = fit_rgb24(&src, 321, 241, 640, 480);
        assert_eq!(fitted.len(), 640 * 480 * 3);
        assert_eq!(video_target_size(1281, 721, 0), (1280, 720));
        assert_eq!(video_target_size(800, 600, 1), (1280, 720));
        assert_eq!(video_target_size(800, 600, 2), (1920, 1080));
        assert_eq!(utc_timestamp(0), "1970-01-01_00-00-00");
    }

    #[test]
    fn saves_png_and_muxes_mp4_when_ffmpeg_exists() {
        let dir = std::env::temp_dir().join(format!("yamanote-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let png = dir.join("shot.png");
        let rgb = vec![96u8; 64 * 36 * 3];
        save_png_rgb24(&png, rgb.clone(), 64, 36).unwrap();
        let bytes = fs::read(&png).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        if has_ffmpeg() {
            let shared = Arc::new(Mutex::new(Shared {
                frames: VecDeque::new(),
                sound: VecDeque::new(),
                sound_room: 32728 * 4,
                sound_skip: 0,
                sound_total: 0,
                ending: true,
                failed: false,
            }));
            {
                let mut sh = shared.lock().unwrap();
                sh.frames.push_back(VideoFrame {
                    rgb: vec![40u8; 320 * 180 * 3],
                    w: 320,
                    h: 180,
                    times: 12,
                });
                for i in 0..(32728 / 5) {
                    let s = if i % 64 < 32 { 3000i16 } else { -3000i16 };
                    sh.sound.push_back(s);
                    sh.sound.push_back(s);
                }
            }
            let stem = dir.join("clip");
            assert!(run_video_worker(&stem, (320, 180), 32728, &shared));
            let mp4 = stem.with_extension("mp4");
            assert!(mp4.is_file() && fs::metadata(&mp4).unwrap().len() > 256);
            assert!(!dir.join("clip.part.mkv").exists());
            assert!(!dir.join("clip.part.wav").exists());
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
