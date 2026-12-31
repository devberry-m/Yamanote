mod capture;
mod demo;
mod draws;
mod explore;
mod fixes;
mod game;
mod hooks;
mod icon;
mod layout;
mod menu;
mod options;
mod pieces;
mod rules;
mod screens;
mod settings;
mod sound;
mod stage;
mod trace;
mod window;

use options::Options;
use std::{fs, io::Write, path::Path};
use window::Poll;
use zakuro_common::Screen;
use zakuro_core::{replay::Replay, FrameOutcome, System};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn save(path: &Path, (pixels, w, h): &zakuro_core::Screen) -> Result<()> {
    let mut f = std::io::BufWriter::new(fs::File::create(path)?);
    write!(f, "P6\n{w} {h}\n255\n")?;
    for p in pixels.as_chunks::<4>().0 {
        f.write_all(&p[..3])?;
    }
    f.flush()?;
    Ok(())
}

fn wav(path: &Path, samples: &[i16]) -> Result<()> {
    let rate = zakuro_core::AUDIO_SAMPLE_RATE.round() as u32;
    let size = samples.len() as u32 * 2;
    let mut f = std::io::BufWriter::new(fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(size + 36).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 4).to_le_bytes())?;
    f.write_all(b"\x04\0\x10\0data")?;
    f.write_all(&size.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()?;
    Ok(())
}

/// Write both screens, and any memory ranges asked for, of one frame.
fn capture_raw(dir: &Path, o: &Options, s: &mut System, frame: u64) -> Result<()> {
    for (name, screen) in [("top", Screen::Top), ("bottom", Screen::Bottom)] {
        save(
            &dir.join(format!("{name}-{frame}.ppm")),
            &s.read_screen_scaled(screen),
        )?;
    }
    for &(address, len) in &o.snapshot {
        let mut bytes = vec![0; len as usize];
        s.memory.read_bytes(address, &mut bytes);
        fs::write(dir.join(format!("mem-{frame}-{address:08x}.bin")), bytes)?;
    }
    Ok(())
}

fn headless_debug_overlay(
    s: &mut System,
    screens: &screens::Screens,
    both: &stage::Both,
    frame: u64,
    o: &Options,
    audio: &[[i16; 2]],
) -> (Vec<u8>, u32, u32) {
    let fit = layout::fit(o.size.0 as f32, o.size.1 as f32);
    let mut peak = 0u16;
    let mut sum_sq = 0f64;
    for &[l, r] in audio {
        peak = peak.max(l.unsigned_abs()).max(r.unsigned_abs());
        sum_sq += (l as f64).powi(2) + (r as f64).powi(2);
    }
    let rms = if audio.is_empty() {
        0.0
    } else {
        (sum_sq / (audio.len() * 2) as f64).sqrt() as f32
    };
    let state_ptr = window::read_u32(s, hooks::STATE);
    let battle_id = (0x0800_0000..0x0c00_0000)
        .contains(&state_ptr)
        .then(|| window::read_u16(s, state_ptr + 0x508))
        .filter(|&b| b != 0xffff);
    let info = menu::DebugInfo {
        frame,
        fps: 60.0,
        frame_ms: 0.0,
        speed: 1.0,
        speed_mode: "",
        res_scale: o.resolution,
        win_size: o.size,
        view_tag: "1-Scr R",
        in_demo: o.demo,
        layout: layout::inspect(screens.top, Some(both), &screens.scene),
        top_draws: screens.scene.top_draws,
        bottom_draws: screens.scene.bottom_draws,
        pieces: screens.scene.pieces.len(),
        game_screen: window::read_u8(s, 0x003b_5efc),
        game_next: window::read_u8(s, 0x003b_5efe),
        battle_id,
        audio_samples: audio.len(),
        audio_peak: peak,
        audio_rms: rms,
        audio_queue_ms: 0,
        audio_state: "HEADLESS",
    };
    menu::debug_overlay(&info, fit.width, fit.scale)
}

const EXIT_NOT_READY: i32 = 20;

fn run_prepare(o: &Options) -> i32 {
    println!("progress 0.2 Checking cartridge");
    let _ = std::io::stdout().flush();
    if !o.game.is_file() {
        println!("wrong-input game Cartridge file not found.");
        return 1;
    }
    if let Err(e) = game::verify(&o.game) {
        println!("wrong-input game {e}");
        return 1;
    }
    if let Err(e) = fs::create_dir_all(&o.data) {
        eprintln!("yamanote: {e}");
        return 1;
    }
    if !o.data.join("settings.txt").is_file() {
        settings::save(&o.data);
    }
    let marker = format!("program={:016X}\nproduct=CTR-P-AMTE\n", game::TITLE);
    if let Err(e) = fs::write(o.data.join("prepared.txt"), marker) {
        eprintln!("yamanote: {e}");
        return 1;
    }
    println!("progress 1 Ready");
    0
}

fn run() -> Result<()> {
    let Some(mut o) = Options::parse()? else {
        return Ok(());
    };
    if o.prepare {
        std::process::exit(run_prepare(&o));
    }
    if o.play && !o.game.is_file() {
        eprintln!("yamanote: Decrypted cartridge not found. Run Easy Setup again.");
        std::process::exit(EXIT_NOT_READY);
    }
    let code = game::verify(&o.game)?;
    if o.verify {
        return Ok(());
    }
    let root_data = o.data.clone();
    let captures_dir = root_data.join("captures");
    fs::create_dir_all(&captures_dir)?;
    // Headless test replays default to unmodified 3DS rules unless explicitly configured.
    if o.headless {
        settings::unmodified();
    } else {
        settings::load(&root_data);
    }
    if let Some(text) = &o.fixes {
        settings::choose_fixes(text)?;
    }
    for text in &o.options {
        settings::choose(text)?;
    }
    if o.resolution == 0 {
        o.resolution = match o.headless {
            true => 1,
            false => settings::get(settings::Id::Sharpness) as u32 + 1,
        };
    }

    let mut in_demo = o.demo;
    let mut demo_reset = o.demo_reset;
    let mut window = match o.headless {
        true => None,
        false => Some(window::Window::new(&root_data, o.size, in_demo)?),
    };
    let mut stage = match &o.layout {
        Some(_) if o.headless => Some(stage::in_memory(o.size.0, o.size.1)?),
        _ => None,
    };

    loop {
        let mut boot_opts = Options {
            game: o.game.clone(),
            data: root_data.clone(),
            demo: in_demo,
            demo_reset,
            verify: false,
            prepare: false,
            play: false,
            headless: o.headless,
            frames: o.frames,
            resolution: o.resolution,
            size: o.size,
            replay: o.replay.clone(),
            clock: o.clock,
            name: o.name.clone(),
            fixes: o.fixes.clone(),
            options: o.options.clone(),
            dump: o.dump.clone(),
            snapshot: o.snapshot.clone(),
            draws: o.draws,
            poke: o.poke.clone(),
            trace: o.trace.clone(),
            sound: o.sound.clone(),
            explore: o.explore,
            layout: o.layout.clone(),
            checkpoint: o.checkpoint.clone(),
            resume: o.resume.clone(),
            interpret: o.interpret,
        };
        let demo_plan = if in_demo {
            let (demo_dir, plan) = demo::prepare(&root_data, demo_reset)?;
            boot_opts.data = demo_dir;
            Some(plan)
        } else {
            None
        };

        let mut replay = boot_opts.replay.as_deref().map(Replay::open).transpose()?;
        let clock = replay
            .as_ref()
            .map(Replay::clock)
            .or(boot_opts.clock)
            .or(boot_opts.explore.map(|_| 4_000_000_000_000));
        let mut s = game::boot(&boot_opts, &code, clock)?;
        let scene = mido::scene::Scene::begin(
            replay.is_some(),
            |key| match key {
                "SCENE_SAVE" => boot_opts.checkpoint.clone(),
                "SCENE_LOAD" => boot_opts.resume.clone(),
                _ => None,
            },
            &mut s,
        )?;
        screens::watch(&mut s.gpu);
        let mut screens = screens::Screens::default();
        let mut tables = rules::Tables::new(boot_opts.interpret);
        let mut explorer = boot_opts
            .explore
            .map(|seed| {
                fs::File::create(boot_opts.data.join("explored.txt"))
                    .map(|file| explore::Explorer::new(seed, scene.start, file))
            })
            .transpose()?;
        let mut faults = Vec::new();
        let mut heard: Vec<i16> = Vec::new();
        let mut done = scene.start;
        let mut switch_demo = None;

        for frame in scene.start + 1..=boot_opts.frames {
            let demo_boot = if replay.is_none() && explorer.is_none() && scene.start == 0 {
                demo_plan.and_then(|plan| demo::boot_input(plan, frame - 1))
            } else {
                None
            };
            let live = if demo_boot.is_some() {
                Default::default()
            } else if let Some(w) = window.as_mut() {
                match w.poll()? {
                    Poll::Input(input) => input,
                    Poll::SwitchDemo { enable, reset } => {
                        switch_demo = Some((enable, reset));
                        break;
                    }
                    Poll::Quit => break,
                }
            } else {
                Default::default()
            };
            s.set_input(match (demo_boot, explorer.as_mut(), replay.as_mut()) {
                (Some(d), _, _) => d,
                (None, Some(e), _) => e.input(frame - 1)?,
                (None, _, Some(r)) if window.is_none() => r.input(frame - 1),
                _ => live,
            });
            let listing = boot_opts.draws
                && (boot_opts.dump.contains(&frame) || boot_opts.dump.contains(&(frame + 1)));
            if listing {
                draws::begin(&mut s.gpu);
            }
            trace::frame(frame);
            fixes::apply(&mut s.memory);
            tables.apply(&mut s.memory, &code)?;
            let outcome = s.run_frame();
            if listing {
                let list = draws::end(&mut s.gpu);
                fs::write(captures_dir.join(format!("draws-{frame}.txt")), list)?;
            }
            if outcome != FrameOutcome::Completed {
                capture_raw(&captures_dir, &boot_opts, &mut s, frame)?;
                return Err(format!(
                    "{outcome:?} at frame {frame}, pc {:08x}",
                    s.cpu.current_pc()
                )
                .into());
            }
            done = frame;
            if let Some(k) = s.keyboard_request() {
                println!("keyboard frame={frame}");
                let ok = k.buttons.len().saturating_sub(1);
                s.answer_keyboard(&boot_opts.name, ok);
            }
            for (_, address, bytes) in boot_opts.poke.iter().filter(|p| p.0 == frame) {
                s.memory.write_bytes(*address, bytes);
            }
            let now = s.memory.fault_summary();
            if now.len() != faults.len() {
                eprintln!("fault frame={frame} {now:x?}");
                faults = now;
            }
            let audio = s.take_audio();
            if boot_opts.sound.is_some() {
                heard.extend_from_slice(audio.as_flattened());
            }
            let before = screens.top;
            screens.look(&mut s);
            if boot_opts.headless && screens.top != before {
                println!("screen frame={frame} {:?}", screens.top);
            }
            if boot_opts.dump.contains(&frame) {
                capture_raw(&captures_dir, &boot_opts, &mut s, frame)?;
                if let (Some(stage), Some(names)) = (stage.as_mut(), &boot_opts.layout) {
                    let both = stage::Both::read(&mut s);
                    let width = layout::fit(boot_opts.size.0 as f32, boot_opts.size.1 as f32).width;
                    let items = layout::arrange(
                        screens.top,
                        &both,
                        &screens.scene,
                        width,
                        &layout::Look::named(names),
                    );
                    stage.load_scene(&mut s, &screens.scene)?;
                    stage.draw(&both, &items)?;
                    if settings::on(settings::Id::DebugOverlay) {
                        let (px, dw, dh) = headless_debug_overlay(
                            &mut s, &screens, &both, frame, &boot_opts, &audio,
                        );
                        stage.cover(&px, dw, dh)?;
                    }
                    let path = captures_dir.join(format!("one-{frame}.bmp"));
                    stage.canvas.read_pixels(None)?.save_bmp(path)?;
                }
            }
            scene.finish_frame(&boot_opts.data, &mut s, frame)?;
            if demo_boot.is_none() {
                if let Some(w) = window.as_mut() {
                    w.sound(&audio)?;
                    let shot = boot_opts
                        .dump
                        .contains(&frame)
                        .then(|| captures_dir.join(format!("window-{frame}.bmp")));
                    w.show(
                        &mut s,
                        &screens,
                        frame,
                        boot_opts.resolution,
                        shot.as_deref(),
                    )?;
                }
            }
        }

        if let Some((enable, reset)) = switch_demo {
            in_demo = enable;
            demo_reset = reset;
            if let Some(w) = window.as_mut() {
                w.set_demo_mode(in_demo);
            }
            continue;
        }

        if let Some(w) = &window {
            println!("{}", w.speed());
        }
        if let Some(path) = &boot_opts.sound {
            wav(path, &heard)?;
        }
        println!(
            "frames={done} direct={} interpreted={} unmapped={}",
            s.recompiled_instructions,
            s.interpreted_instructions,
            faults.len()
        );
        break;
    }
    Ok(())
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    if let Err(e) = run() {
        eprintln!("yamanote: {e}");
        std::process::exit(1);
    }
}
