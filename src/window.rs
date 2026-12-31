//! The window, player input, fractional fast-forward pacing, sound output, capture hotkeys, and debug overlay.
use crate::{
    capture::Capture,
    demo,
    hooks::STATE,
    icon,
    layout::{self, Look},
    menu::{self, DebugInfo, Menu, MenuAction, MenuContext},
    screens::{Scene, Screens, Top},
    settings::{self, on, Id},
    stage::{Both, Stage},
    Result,
};
use sdl3::{
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
    event::Event,
    gamepad::{Axis, Button, Gamepad},
    keyboard::Scancode as Key,
    mouse::MouseButton,
};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zakuro_core::{
    kernel::thread::CPU_CLOCK_HZ,
    services::hid::{InputState, PadState as Pad},
    System, AUDIO_SAMPLE_RATE, CYCLES_PER_FRAME,
};

const KEYS: &[(Key, Pad)] = &[
    (Key::Return, Pad::A),
    (Key::Escape, Pad::B),
    (Key::X, Pad::X),
    (Key::C, Pad::Y),
    (Key::Q, Pad::L),
    (Key::E, Pad::R),
    (Key::Backspace, Pad::SELECT),
    (Key::Space, Pad::START),
    (Key::Up, Pad::UP),
    (Key::Down, Pad::DOWN),
    (Key::Left, Pad::LEFT),
    (Key::Right, Pad::RIGHT),
];
/// By label as on a 3DS: its A is on the right, its B at the bottom.
const PADS: &[(Button, Pad)] = &[
    (Button::East, Pad::A),
    (Button::South, Pad::B),
    (Button::North, Pad::X),
    (Button::West, Pad::Y),
    (Button::LeftShoulder, Pad::L),
    (Button::RightShoulder, Pad::R),
    (Button::Back, Pad::SELECT),
    (Button::Start, Pad::START),
    (Button::DPadUp, Pad::UP),
    (Button::DPadDown, Pad::DOWN),
    (Button::DPadLeft, Pad::LEFT),
    (Button::DPadRight, Pad::RIGHT),
];

/// Outcome of polling the window before a guest frame.
pub enum Poll {
    Input(InputState),
    SwitchDemo { enable: bool, reset: bool },
    Quit,
}

#[derive(Clone, Copy, Default)]
struct GuestTelemetry {
    frame: u64,
    res_scale: u32,
    game_screen: u8,
    game_next: u8,
    battle_id: Option<u16>,
}

#[derive(Clone, PartialEq, Eq)]
struct HudKey {
    rec_secs: Option<u64>,
    fast_label: Option<&'static str>,
    notice: Option<String>,
    below_debug: bool,
    size: (u32, u32),
}

type RgbaCover = (Vec<u8>, u32, u32);

pub struct Window {
    stage: Stage<sdl3::video::Window>,
    /// The whole top screen is over the picture (`Tab` / `R3`).
    full: bool,
    /// The last picture of the game, and what its screens showed.
    last: Option<Both>,
    top: Top,
    scene: Scene,
    menu: Option<Menu>,
    /// Cached menu RGBA surface while paused in `F3`, and cached live HUD chrome surface.
    menu_cover: Option<RgbaCover>,
    hud_cover: Option<(HudKey, RgbaCover)>,
    /// Buttons that count again once they were let go: those that closed the menu or triggered a Select chord.
    spent: Pad,
    /// Suppresses touch pass-through until left mouse is released after closing the Options overlay.
    mouse_spent: bool,
    /// Active playback speed (`1.0`, `1.25`, `1.5`, `1.75`, `2.0`, `3.0`, `4.0`) and presentation accumulator.
    speed: f32,
    fast_held: bool,
    fast_toggled: bool,
    present_due: f32,
    /// Force the next guest frame to render & present immediately (e.g. when a screenshot is queued).
    force_present: bool,
    /// Whether the window fills the screen.
    filled: bool,
    /// Root folder where `settings.txt` and `captures/` live (`user/`).
    root_data: PathBuf,
    in_demo: bool,
    pending_demo: Option<(bool, bool)>,
    /// A transient toast line over the picture, and until when.
    notice: Option<(String, Instant)>,
    capture: Capture,
    guest: GuestTelemetry,
    audio_history: VecDeque<(u16, f32)>,
    last_audio_samples: usize,
    fps_window: VecDeque<Instant>,
    events: sdl3::EventPump,
    pads: Option<sdl3::GamepadSubsystem>,
    pad: Option<Gamepad>,
    audio: Option<AudioStreamOwner>,
    playing: bool,
    next: Instant,
    /// When the last frame was over, and how long each took to make, in milliseconds.
    over: Instant,
    took: Vec<f32>,
}

impl Window {
    pub fn new(root_data: &Path, (w, h): (u32, u32), in_demo: bool) -> Result<Self> {
        let sdl = sdl3::init()?;
        let title = if in_demo {
            "Yamanote (Demo Sandbox)"
        } else {
            "Yamanote"
        };
        let mut window_builder = sdl.video()?.window(title, w, h);
        let mut window = window_builder.resizable().position_centered().build()?;
        if let Ok(fmt) =
            sdl3::pixels::PixelFormat::try_from(sdl3::sys::pixels::SDL_PIXELFORMAT_RGBA32)
        {
            let mut rgba = icon::RGBA.to_vec();
            if let Ok(surf) = sdl3::surface::Surface::from_data(
                &mut rgba,
                icon::SIZE,
                icon::SIZE,
                icon::SIZE * 4,
                fmt,
            ) {
                window.set_icon(&surf);
            };
        }
        let canvas = window.into_canvas();
        let spec = AudioSpec {
            freq: Some(AUDIO_SAMPLE_RATE.round() as i32),
            channels: Some(2),
            format: Some(AudioFormat::s16_sys()),
        };
        let audio = sdl
            .audio()
            .and_then(|a| a.open_playback_device(&spec))
            .and_then(|d| d.open_device_stream(Some(&spec)))
            .map_err(|e| log::warn!("No sound: {e}"))
            .ok();
        let creator = canvas.texture_creator();
        let welcome = if in_demo {
            "Demo Sandbox  |  F3 Options  |  F4 Debug  |  F9 Shot  |  F10 Record"
        } else {
            "Press F3 or L3 (Left Stick) for Options"
        };
        Ok(Self {
            stage: Stage::new(canvas, creator),
            full: false,
            last: None,
            top: Top::default(),
            scene: Scene::default(),
            menu: None,
            menu_cover: None,
            hud_cover: None,
            spent: Pad::empty(),
            mouse_spent: false,
            speed: 1.0,
            fast_held: false,
            fast_toggled: false,
            present_due: 1.0,
            force_present: false,
            filled: false,
            root_data: root_data.into(),
            in_demo,
            pending_demo: None,
            notice: Some((welcome.into(), Instant::now() + Duration::from_secs(6))),
            capture: Capture::new(root_data.join("captures")),
            guest: GuestTelemetry::default(),
            audio_history: VecDeque::with_capacity(16),
            last_audio_samples: 0,
            fps_window: VecDeque::with_capacity(64),
            events: sdl.event_pump()?,
            pads: sdl.gamepad().ok(),
            pad: None,
            audio,
            playing: false,
            next: Instant::now(),
            over: Instant::now(),
            took: Vec::new(),
        })
    }

    /// Updates Demo Sandbox state and window title after a live reboot between personal saves and `user/demo/`.
    pub fn set_demo_mode(&mut self, in_demo: bool) {
        self.in_demo = in_demo;
        self.last = None;
        self.top = Top::default();
        self.scene = Scene::default();
        self.next = Instant::now();
        self.over = Instant::now();
        let title = if in_demo {
            "Yamanote (Demo Sandbox)"
        } else {
            "Yamanote"
        };
        let _ = self.stage.canvas.window_mut().set_title(title);
        self.toast(if in_demo {
            "Demo Sandbox loaded (isolated in user/demo/)"
        } else {
            "Returned to personal saves (user/)"
        });
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now() + Duration::from_millis(2800)));
    }

    fn drain_capture_toasts(&mut self) {
        while let Some(msg) = self.capture.take_toast() {
            self.toast(msg);
        }
    }

    fn menu_context(&self) -> MenuContext {
        MenuContext {
            recording_secs: self.capture.recording_seconds(),
            demo_available: demo::available(),
            in_demo: self.in_demo,
        }
    }

    fn apply_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::None => (),
            MenuAction::TakeScreenshot => {
                self.capture.request_screenshot();
                self.force_present = true;
            }
            MenuAction::ToggleVideo => self.toggle_recording(),
            MenuAction::EnterDemo => self.pending_demo = Some((true, false)),
            MenuAction::ResetDemo => self.pending_demo = Some((true, true)),
            MenuAction::ExitDemo => self.pending_demo = Some((false, false)),
        }
    }

    /// Polls window events and returns the next guest input (waiting while `F3` Options is open).
    pub fn poll(&mut self) -> Result<Poll> {
        loop {
            if !self.events() {
                self.keep();
                return Ok(Poll::Quit);
            }
            self.drain_capture_toasts();
            if let Some((enable, reset)) = self.pending_demo.take() {
                self.capture.stop_video();
                self.keep();
                return Ok(Poll::SwitchDemo { enable, reset });
            }
            let mut input = self.input();
            let ctx = self.menu_context();
            let Some(menu) = &mut self.menu else {
                self.spent &= input.buttons;
                input.buttons &= !self.spent;
                self.faster()?;
                return Ok(Poll::Input(input));
            };
            menu.set_context(ctx);
            self.capture.tick_paused();
            let mut held = input.buttons;
            for (button, far) in [
                (Pad::LEFT, input.circle_x < -0.6),
                (Pad::RIGHT, input.circle_x > 0.6),
                (Pad::UP, input.circle_y > 0.6),
                (Pad::DOWN, input.circle_y < -0.6),
            ] {
                held.set(button, held.contains(button) || far);
            }
            if !menu.step(held, Instant::now()) {
                let act = menu.take_action();
                self.close(input.buttons);
                self.apply_menu_action(act);
                continue;
            }
            self.fill();
            self.paint(None)?;
            std::thread::sleep(Duration::from_millis(12));
        }
    }

    fn open(&mut self) {
        self.menu_cover = None;
        let mut m = Menu::new(Pad::all());
        m.set_context(self.menu_context());
        self.menu = Some(m);
        if let Some(a) = &self.audio {
            self.playing = a.pause().is_err();
        }
    }

    fn close(&mut self, held: Pad) {
        (self.menu, self.menu_cover) = (None, None);
        self.spent = held;
        self.mouse_spent = true;
        self.fps_window.clear();
        self.next = Instant::now();
        self.over = Instant::now();
        self.keep();
    }

    fn keep(&self) {
        settings::save(&self.root_data);
    }

    fn change(&mut self, id: Id) {
        settings::turn(id, true);
        self.keep();
        if let Some(m) = &mut self.menu {
            m.fresh = true;
        }
    }

    fn toggle_debug_overlay(&mut self) {
        self.change(Id::DebugOverlay);
        let state = if on(Id::DebugOverlay) { "On" } else { "Off" };
        self.toast(format!("Debug Overlay: {state}"));
    }

    fn toggle_fast_forward(&mut self) {
        self.fast_toggled ^= true;
        self.force_present = true;
    }

    fn step_fast_speed(&mut self, forward: bool) {
        settings::turn(Id::Fast, forward);
        self.keep();
        if let Some(m) = &mut self.menu {
            m.fresh = true;
        }
        self.force_present = true;
        if !(self.fast_held || self.fast_toggled) {
            let label = settings::ALL[Id::Fast as usize].values[settings::get(Id::Fast)];
            self.toast(format!("Fast-Forward Speed: {label}"));
        }
    }

    fn toggle_recording(&mut self) {
        let size = self
            .stage
            .canvas
            .output_size()
            .unwrap_or_else(|_| self.stage.canvas.window().size());
        let queued_secs = self
            .audio
            .as_ref()
            .and_then(|a| a.available_bytes().ok())
            .map_or(0.0, |b| b.max(0) as f64 / (AUDIO_SAMPLE_RATE * 4.0));
        self.capture.toggle_video(size, queued_secs);
        self.force_present = true;
        self.drain_capture_toasts();
    }

    /// Makes the window fill the screen, or not, as chosen.
    fn fill(&mut self) {
        let wanted = on(Id::FullScreen);
        if wanted != self.filled {
            self.filled = wanted;
            if let Err(e) = self.stage.canvas.window_mut().set_fullscreen(wanted) {
                log::warn!("Full screen: {e}");
            }
            if let Some(m) = &mut self.menu {
                m.fresh = true;
            }
        }
    }

    /// Updates playback speed and SDL audio stream ratio from hold (`Shift`/`RT`) or toggle (`T`).
    fn faster(&mut self) -> Result<()> {
        let keys = self.events.keyboard_state();
        let trigger = |p: &Gamepad| p.axis(Axis::TriggerRight) > 0x4000;
        self.fast_held = keys.is_scancode_pressed(Key::LShift)
            || keys.is_scancode_pressed(Key::RShift)
            || self.pad.as_ref().is_some_and(trigger);
        let speed = if self.fast_held || self.fast_toggled {
            settings::fast_speed()
        } else {
            1.0
        };
        if (speed - self.speed).abs() > 1e-4 {
            self.speed = speed;
            self.force_present = true;
            if let Some(a) = &self.audio {
                unsafe { sdl3::sys::audio::SDL_SetAudioStreamFrequencyRatio(a.raw(), speed) };
            }
        }
        Ok(())
    }

    /// Goes through what happened to the window. False when it was closed.
    fn events(&mut self) -> bool {
        let events: Vec<Event> = self.events.poll_iter().collect();
        let select_chord = self.pad.as_ref().is_some_and(|p| p.button(Button::Back));
        for event in events {
            log::debug!("{event:?}");
            match event {
                Event::Quit { .. } => return false,
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } => match key {
                    Key::Tab => self.full ^= true,
                    Key::F1 => self.change(Id::Screens),
                    Key::F2 => self.change(Id::Column),
                    Key::F3 => self.options(),
                    Key::F4 => self.toggle_debug_overlay(),
                    Key::T if self.menu.is_none() => self.toggle_fast_forward(),
                    Key::LeftBracket if self.menu.is_none() => self.step_fast_speed(false),
                    Key::RightBracket if self.menu.is_none() => self.step_fast_speed(true),
                    Key::F9 | Key::F12 | Key::PrintScreen if self.menu.is_none() => {
                        self.capture.request_screenshot();
                        self.force_present = true;
                    }
                    Key::I if self.menu.is_none() => {
                        self.capture.request_screenshot();
                        self.force_present = true;
                    }
                    Key::F10 if self.menu.is_none() => self.toggle_recording(),
                    Key::O if self.menu.is_none() => self.toggle_recording(),
                    Key::F11 => self.change(Id::FullScreen),
                    _ => (),
                },
                Event::GamepadButtonDown {
                    button: Button::Misc1,
                    ..
                } if self.menu.is_none() => {
                    self.capture.request_screenshot();
                    self.force_present = true;
                }
                Event::GamepadButtonDown { button, .. } if select_chord && self.menu.is_none() => {
                    match button {
                        Button::West => {
                            self.spent |= Pad::SELECT | Pad::Y;
                            self.toggle_debug_overlay();
                        }
                        Button::LeftShoulder => {
                            self.spent |= Pad::SELECT | Pad::L;
                            self.capture.request_screenshot();
                            self.force_present = true;
                        }
                        Button::RightShoulder => {
                            self.spent |= Pad::SELECT | Pad::R;
                            self.toggle_recording();
                        }
                        Button::RightStick => {
                            self.spent |= Pad::SELECT;
                            self.toggle_fast_forward();
                        }
                        Button::LeftStick => self.options(),
                        _ => (),
                    }
                }
                Event::GamepadButtonDown {
                    button: Button::RightStick,
                    ..
                } => self.full ^= true,
                Event::GamepadButtonDown {
                    button: Button::LeftStick,
                    ..
                } => self.options(),
                Event::MouseMotion { x, y, .. } => self.point(x, y, false),
                Event::MouseButtonDown {
                    x,
                    y,
                    mouse_btn: MouseButton::Left,
                    ..
                } => self.point(x, y, true),
                Event::Window { .. } => {
                    self.menu_cover = None;
                    self.hud_cover = None;
                    if let Some(m) = &mut self.menu {
                        m.fresh = true;
                    }
                }
                _ => (),
            }
        }
        self.fill();
        true
    }

    fn options(&mut self) {
        match self.menu {
            Some(_) => self.close(Pad::all()),
            None => self.open(),
        }
    }

    fn point(&mut self, x: f32, y: f32, pressed: bool) {
        let (w, h) = self.stage.canvas.window().size();
        let f = layout::fit(w as f32, h as f32);
        let mut action = None;
        if let Some(m) = &mut self.menu {
            if !m.point(
                f.width,
                (x - f.left) / f.scale,
                (y - f.top) / f.scale,
                pressed,
            ) {
                action = Some(m.take_action());
            }
        }
        if let Some(act) = action {
            self.close(Pad::all());
            self.apply_menu_action(act);
        }
    }

    /// What the player holds down right now.
    fn input(&mut self) -> InputState {
        if !self.pad.as_ref().is_some_and(Gamepad::connected) {
            self.pad = self.pads.as_ref().and_then(|p| {
                let ids = p.gamepads().ok()?;
                ids.into_iter().find_map(|id| p.open(id).ok())
            });
        }
        let mut input = InputState::default();
        let keys = self.events.keyboard_state();
        let held = |k| keys.is_scancode_pressed(k);
        for &(key, button) in KEYS {
            if held(key) {
                input.buttons |= button;
            }
        }
        let side = |more, less| held(more) as i8 as f32 - held(less) as i8 as f32;
        let (mut x, mut y) = (side(Key::D, Key::A), side(Key::W, Key::S));
        if let Some(p) = &self.pad {
            for &(from, button) in PADS {
                if p.button(from) {
                    input.buttons |= match button {
                        Pad::A if on(Id::Confirm) => Pad::B,
                        Pad::B if on(Id::Confirm) => Pad::A,
                        other => other,
                    };
                }
            }
            let axis = |a| p.axis(a) as f32 / 32768.;
            if x == 0. && y == 0. {
                (x, y) = (axis(Axis::LeftX), -axis(Axis::LeftY));
            }
            (input.c_stick_x, input.c_stick_y) = (axis(Axis::RightX), -axis(Axis::RightY));
        }
        let len = x.hypot(y);
        if len > 0.18 {
            (input.circle_x, input.circle_y) = (x / len.max(1.), y / len.max(1.));
        }
        let mouse = self.events.mouse_state();
        if !mouse.left() {
            self.mouse_spent = false;
        }
        if mouse.left() && self.menu.is_none() && !self.mouse_spent {
            input.touch = self.touched(mouse.x(), mouse.y());
        }
        input
    }

    /// The place on the 3DS's touch screen under a point of the window.
    fn touched(&self, x: f32, y: f32) -> Option<(u16, u16)> {
        let (w, h) = self.stage.canvas.window().size();
        let f = layout::fit(w as f32, h as f32);
        let [left, high, k] = layout::touch(
            self.top,
            self.last.as_ref(),
            Some(&self.scene),
            f.width,
            &Look::chosen(self.full),
        )?;
        let x = ((x - f.left) / f.scale - left) / k;
        let y = ((y - f.top) / f.scale - high) / k;
        ((0.0..320.).contains(&x) && (0.0..240.).contains(&y)).then_some((x as u16, y as u16))
    }

    pub fn sound(&mut self, samples: &[[i16; 2]]) -> Result<()> {
        self.last_audio_samples = samples.len();
        let mut peak = 0u16;
        let mut sum_sq = 0f64;
        for &[l, r] in samples {
            let al = l.unsigned_abs();
            let ar = r.unsigned_abs();
            peak = peak.max(al).max(ar);
            sum_sq += (l as f64).powi(2) + (r as f64).powi(2);
        }
        let rms = if samples.is_empty() {
            0.0
        } else {
            (sum_sq / (samples.len() * 2) as f64).sqrt() as f32
        };
        if self.audio_history.len() >= 15 {
            self.audio_history.pop_front();
        }
        self.audio_history.push_back((peak, rms));

        self.capture.push_sound(samples, self.speed);

        if let Some(a) = &self.audio {
            let max_queued = (AUDIO_SAMPLE_RATE * 4. * 0.20 * self.speed.max(1.0) as f64) as i32;
            if a.available_bytes().unwrap_or(0) <= max_queued {
                a.put_data_i16(samples.as_flattened())?;
            }
            if !self.playing && a.available_bytes()? > (AUDIO_SAMPLE_RATE * 4. * 0.06) as i32 {
                a.resume()?;
                self.playing = true;
            }
        }
        Ok(())
    }

    fn build_debug_info(&self, win_size: (u32, u32)) -> DebugInfo<'static> {
        let fps = if self.fps_window.len() >= 2 {
            let span = self
                .fps_window
                .back()
                .zip(self.fps_window.front())
                .map_or(0.0, |(b, f)| b.duration_since(*f).as_secs_f32());
            if span > 1e-4 {
                (self.fps_window.len() - 1) as f32 / span
            } else {
                60.0
            }
        } else {
            60.0
        };
        let frame_ms = self.took.last().copied().unwrap_or(0.0);
        let speed_mode = match (self.fast_held, self.fast_toggled) {
            (true, _) => "[HOLD]",
            (false, true) => "[TOG]",
            (false, false) => "",
        };
        let view_tag = match (on(Id::Screens), on(Id::Column), self.full) {
            (_, _, true) => "TopPeek",
            (true, _, false) => "2-Scr",
            (false, false, false) => "1-Scr R",
            (false, true, false) => "1-Scr L",
        };
        let (audio_peak, audio_rms) = if self.audio_history.is_empty() {
            (0, 0.0)
        } else {
            let pk = self
                .audio_history
                .iter()
                .map(|&(p, _)| p)
                .max()
                .unwrap_or(0);
            let mean_rms = self.audio_history.iter().map(|&(_, r)| r).sum::<f32>()
                / self.audio_history.len() as f32;
            (pk, mean_rms)
        };
        let (audio_queue_ms, audio_state) = match &self.audio {
            Some(a) => {
                let bytes = a.available_bytes().unwrap_or(0).max(0) as f64;
                let ms = (bytes / (AUDIO_SAMPLE_RATE * 4. * self.speed.max(1.0) as f64) * 1000.0)
                    .round() as u32;
                (ms, if self.playing { "PLAY" } else { "BUF" })
            }
            None => (0, "NONE"),
        };
        DebugInfo {
            frame: self.guest.frame,
            fps,
            frame_ms,
            speed: self.speed,
            speed_mode,
            res_scale: self.guest.res_scale,
            win_size,
            view_tag,
            in_demo: self.in_demo,
            layout: layout::inspect(self.top, self.last.as_ref(), &self.scene),
            top_draws: self.scene.top_draws,
            bottom_draws: self.scene.bottom_draws,
            pieces: self.scene.pieces.len(),
            game_screen: self.guest.game_screen,
            game_next: self.guest.game_next,
            battle_id: self.guest.battle_id,
            audio_samples: self.last_audio_samples,
            audio_peak,
            audio_rms,
            audio_queue_ms,
            audio_state,
        }
    }

    /// Renders the game frame, captures screenshot/video pixels if due, and composites HUD overlays.
    fn paint(&mut self, shot: Option<&Path>) -> Result<()> {
        let (w, h) = self.stage.canvas.output_size()?;
        let fit = layout::fit(w as f32, h as f32);
        self.stage.sharp = on(Id::Pixels);
        if let Some(both) = &self.last {
            let look = Look::chosen(self.full);
            let items = layout::arrange(self.top, both, &self.scene, fit.width, &look);
            self.stage.draw(both, &items)?;
        }

        let show_debug = on(Id::DebugOverlay);
        let include_debug = on(Id::CaptureOverlay);
        let debug_before_capture = show_debug && include_debug && self.menu.is_none();
        if debug_before_capture {
            let info = self.build_debug_info((w, h));
            let (px, dw, dh) = menu::debug_overlay(&info, fit.width, fit.scale);
            self.stage.cover(&px, dw, dh)?;
        }

        let want_capture = self.menu.is_none() && self.capture.needs_frame();
        if shot.is_some() || want_capture {
            let pixels = self.stage.canvas.read_pixels(None)?;
            if let Some(path) = shot {
                pixels.save_bmp(path)?;
            }
            if want_capture {
                self.capture.submit_canvas(&pixels);
            }
        }
        self.drain_capture_toasts();

        if show_debug && !debug_before_capture {
            let info = self.build_debug_info((w, h));
            let (px, dw, dh) = menu::debug_overlay(&info, fit.width, fit.scale);
            self.stage.cover(&px, dw, dh)?;
        }

        self.notice.take_if(|n| n.1 < Instant::now());
        if let Some(menu) = &mut self.menu {
            if menu.fresh || self.menu_cover.is_none() {
                menu.fresh = false;
                self.menu_cover = Some(menu.draw(fit.width, fit.scale, self.pad.is_some()));
            }
            if let Some((pixels, mw, mh)) = &self.menu_cover {
                self.stage.cover(pixels, *mw, *mh)?;
            }
        } else {
            let fast_label = ((self.fast_held || self.fast_toggled)
                && settings::fast_speed() > 1.0 + 1e-4)
                .then(|| settings::ALL[Id::Fast as usize].values[settings::get(Id::Fast)]);
            let rec_secs = self.capture.recording_seconds();
            let notice = self.notice.as_ref().map(|(s, _)| s.clone());
            if rec_secs.is_none() && fast_label.is_none() && notice.is_none() {
                self.hud_cover = None;
            } else {
                let key = HudKey {
                    rec_secs,
                    fast_label,
                    notice,
                    below_debug: show_debug,
                    size: (w, h),
                };
                if self.hud_cover.as_ref().is_none_or(|(k, _)| k != &key) {
                    self.hud_cover = menu::hud_chrome(
                        key.rec_secs,
                        key.fast_label,
                        key.notice.as_deref(),
                        key.below_debug,
                        fit.width,
                        fit.scale,
                    )
                    .map(|cover| (key, cover));
                }
                if let Some((_, (pixels, cw, ch))) = &self.hud_cover {
                    self.stage.cover(pixels, *cw, *ch)?;
                }
            }
        }

        self.stage.canvas.present();
        Ok(())
    }

    /// Presents the frame when due under the fractional speed accumulator and paces to the guest clock.
    pub fn show(
        &mut self,
        s: &mut System,
        screens: &Screens,
        frame: u64,
        res_scale: u32,
        shot: Option<&Path>,
    ) -> Result<()> {
        self.guest = read_guest_telemetry(s, frame, res_scale);
        let now_sample = Instant::now();
        self.fps_window.push_back(now_sample);
        while self.fps_window.len() > 60 {
            self.fps_window.pop_front();
        }

        self.present_due += 1.0 / self.speed.max(1.0);
        let force = std::mem::take(&mut self.force_present) || shot.is_some();
        if self.present_due >= 1.0 - 1e-4 || force {
            self.present_due = (self.present_due - 1.0).clamp(0.0, 1.0);
            self.top = screens.top;
            self.scene = screens.scene.clone();
            self.last = Some(Both::read(s));
            self.stage.load_scene(s, &self.scene)?;
            self.paint(shot)?;
        }
        let took = self.over.elapsed().as_secs_f32() * 1000.;
        if took > 12. {
            log::debug!(
                "slow frame {}: {took:.1} ms at speed {:.2}x",
                self.took.len(),
                self.speed
            );
        }
        self.took.push(took);
        let guest_frame = CYCLES_PER_FRAME as f64 / CPU_CLOCK_HZ as f64;
        self.next += Duration::from_secs_f64(guest_frame / self.speed.max(0.25) as f64);
        let now = Instant::now();
        if self.next > now {
            std::thread::sleep(self.next - now);
        } else if now - self.next > Duration::from_millis(100) {
            self.next = now;
        }
        self.over = Instant::now();
        Ok(())
    }

    /// How long the frames took, of the 16.7 milliseconds there are.
    pub fn speed(&self) -> String {
        let mut t = self.took.clone();
        t.sort_by(f32::total_cmp);
        let at = |part: f32| {
            t.get((t.len() as f32 * part) as usize)
                .copied()
                .unwrap_or(0.)
        };
        format!(
            "frame_ms median={:.1} p99={:.1} worst={:.1}",
            at(0.5),
            at(0.99),
            t.last().copied().unwrap_or(0.)
        )
    }
}

pub(crate) fn read_u8(s: &mut System, addr: u32) -> u8 {
    let mut b = [0u8; 1];
    s.memory.read_bytes(addr, &mut b);
    b[0]
}

pub(crate) fn read_u16(s: &mut System, addr: u32) -> u16 {
    let mut b = [0u8; 2];
    s.memory.read_bytes(addr, &mut b);
    u16::from_le_bytes(b)
}

pub(crate) fn read_u32(s: &mut System, addr: u32) -> u32 {
    let mut b = [0u8; 4];
    s.memory.read_bytes(addr, &mut b);
    u32::from_le_bytes(b)
}

fn read_guest_telemetry(s: &mut System, frame: u64, res_scale: u32) -> GuestTelemetry {
    let game_screen = read_u8(s, 0x003b_5efc);
    let game_next = read_u8(s, 0x003b_5efe);
    let state_ptr = read_u32(s, STATE);
    let battle_id = (0x0800_0000..0x0c00_0000)
        .contains(&state_ptr)
        .then(|| read_u16(s, state_ptr + 0x508))
        .filter(|&b| b != 0xffff);
    GuestTelemetry {
        frame,
        res_scale,
        game_screen,
        game_next,
        battle_id,
    }
}
