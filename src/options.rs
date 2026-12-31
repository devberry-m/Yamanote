use crate::Result;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    path::{Path, PathBuf},
};

const HELP: &str = "yamanote --game FILE [--verify | --prepare | --play]
yamanote --game FILE [--data DIR] [--demo] [--demo-reset] [--resolution 1..4 (default: Internal Resolution setting)] [--size WIDTHxHEIGHT] [--replay INPUT] [--clock MILLISECONDS]
    [--name NAME] [--fixes all|none|KEY,...] [--option KEY=VALUE,...] [--headless --frames N] [--dump 100,200] [--snapshot ADDRESS:LENGTH,... (hex)] [--draws] [--sound FILE.wav] [--trace ADDRESS,... (hex)] [--battle NUMBER] [--poke FRAME:ADDRESS:BYTES,... (hex)] [--layout NAME] [--explore SEED]
    [--checkpoint FRAME] [--resume FILE] (replays only) [--interpret]";

pub struct Options {
    pub game: PathBuf,
    pub data: PathBuf,
    pub demo: bool,
    pub demo_reset: bool,
    pub verify: bool,
    pub prepare: bool,
    pub play: bool,
    pub headless: bool,
    pub frames: u64,
    /// How much finer than on the 3DS the game draws; 0 for what the player chose.
    pub resolution: u32,
    /// Of the window, or of the one-screen pictures of a run without one.
    pub size: (u32, u32),
    pub replay: Option<PathBuf>,
    pub clock: Option<u64>,
    /// The answer to the system keyboard.
    pub name: String,
    /// Which repairs to switch on, and other choices, see `settings`.
    pub fixes: Option<String>,
    pub options: Vec<String>,
    pub dump: BTreeSet<u64>,
    pub snapshot: Vec<(u32, u32)>,
    /// Also list the draws of every frame in `dump`.
    pub draws: bool,
    /// Change the game's memory after a frame, for tests: the frame, the address and the bytes.
    pub poke: Vec<(u64, u32, Vec<u8>)>,
    /// Print the calls of these game functions.
    pub trace: Vec<u32>,
    /// Write everything heard into this file.
    pub sound: Option<PathBuf>,
    /// Play by itself instead of from the replay, with this seed for its choices.
    pub explore: Option<u64>,
    /// Also draw the frames in `dump` as one picture, in this layout.
    pub layout: Option<String>,
    /// Save the whole machine after this frame, to go on from there in another run.
    pub checkpoint: Option<OsString>,
    pub resume: Option<OsString>,
    /// Run the game's code one instruction at a time, to check the compiler. Slow, and without our hooks.
    pub interpret: bool,
}

impl Options {
    pub fn parse() -> Result<Option<Self>> {
        let mut args = std::env::args_os().skip(1);
        let (mut game, mut data, mut frames) = (None, None, None);
        let mut o = Self {
            game: PathBuf::new(),
            data: PathBuf::new(),
            demo: false,
            demo_reset: false,
            verify: false,
            prepare: false,
            play: false,
            headless: false,
            frames: u64::MAX,
            resolution: 0,
            size: (1280, 720),
            replay: None,
            clock: None,
            name: "Player".into(),
            fixes: None,
            options: Vec::new(),
            dump: BTreeSet::new(),
            snapshot: Vec::new(),
            draws: false,
            sound: None,
            trace: Vec::new(),
            poke: Vec::new(),
            explore: None,
            layout: None,
            checkpoint: None,
            resume: None,
            interpret: false,
        };
        while let Some(raw_key) = args.next() {
            let raw_str = raw_key.to_string_lossy().into_owned();
            let (key, inline) = match raw_str.split_once('=') {
                Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(OsString::from(v))),
                _ => (raw_str, None),
            };
            let mut value = || {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .ok_or(format!("Missing value for {key}"))
            };
            match key.as_str() {
                "--game" => game = Some(PathBuf::from(value()?)),
                "--data" => data = Some(PathBuf::from(value()?)),
                "--demo" => o.demo = true,
                "--demo-reset" => {
                    o.demo = true;
                    o.demo_reset = true;
                }
                "--replay" => o.replay = Some(PathBuf::from(value()?)),
                "--verify" => o.verify = true,
                "--prepare" => o.prepare = true,
                "--play" => o.play = true,
                "--explore" => o.explore = Some(value()?.to_string_lossy().parse()?),
                "--layout" => o.layout = Some(value()?.to_string_lossy().into()),
                "--draws" => o.draws = true,
                "--interpret" => o.interpret = true,
                "--trace" => {
                    for a in value()?.to_string_lossy().split(',') {
                        o.trace.push(u32::from_str_radix(a, 16)?);
                    }
                }
                "--battle" => {
                    let number: u32 = value()?.to_string_lossy().parse()?;
                    crate::hooks::BATTLE.store(number + 1, std::sync::atomic::Ordering::Relaxed);
                }
                "--poke" => {
                    for one in value()?.to_string_lossy().split(',') {
                        let mut parts = one.split(':');
                        let mut part = || parts.next().ok_or("Expected FRAME:ADDRESS:BYTES");
                        let (frame, address, text) = (part()?, part()?, part()?);
                        let bytes: std::result::Result<Vec<u8>, _> = (0..text.len() / 2)
                            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16))
                            .collect();
                        o.poke
                            .push((frame.parse()?, u32::from_str_radix(address, 16)?, bytes?));
                    }
                }
                "--sound" => o.sound = Some(PathBuf::from(value()?)),
                "--headless" => o.headless = true,
                "--frames" => frames = Some(value()?.to_string_lossy().parse()?),
                "--resolution" => o.resolution = value()?.to_string_lossy().parse()?,
                "--size" => {
                    let text = value()?.to_string_lossy().into_owned();
                    let (w, h) = text
                        .split_once('x')
                        .ok_or("Expected a size like 1280x800")?;
                    o.size = (w.parse()?, h.parse()?);
                }
                "--clock" => o.clock = Some(value()?.to_string_lossy().parse()?),
                "--name" => o.name = value()?.to_string_lossy().into_owned(),
                "--fixes" => o.fixes = Some(value()?.to_string_lossy().into_owned()),
                "--option" => o.options.push(value()?.to_string_lossy().into_owned()),
                "--dump" => {
                    for n in value()?.to_string_lossy().split(',') {
                        o.dump.insert(n.parse()?);
                    }
                }
                "--snapshot" => {
                    for range in value()?.to_string_lossy().split(',') {
                        let (a, n) = range.split_once(':').ok_or("Expected ADDRESS:LENGTH")?;
                        o.snapshot
                            .push((u32::from_str_radix(a, 16)?, u32::from_str_radix(n, 16)?));
                    }
                }
                "--checkpoint" => o.checkpoint = Some(value()?),
                "--resume" => o.resume = Some(value()?),
                "--help" | "-h" => {
                    println!("{HELP}\n\nOptions matching the in-game menu (F3). Saved to user/settings.txt in windowed mode.");
                    for c in crate::settings::ALL {
                        println!("\n{} = {}\n    {}", c.key, c.values.join(" | "), c.about);
                    }
                    return Ok(None);
                }
                _ => return Err(format!("Unexpected argument {key}\n{HELP}").into()),
            }
        }
        if data.is_none() {
            if let Some(env_data) =
                std::env::var_os("RECOMPLAUNCHER_DATA").filter(|v| !v.is_empty())
            {
                data = Some(PathBuf::from(env_data));
            }
        }
        if game.is_none() && !o.prepare && !o.play {
            let bundled = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().and_then(Self::bundled));
            if let Some((rom, saves)) = bundled {
                game = Some(rom);
                data.get_or_insert(saves);
            }
        }
        if o.play && game.as_ref().is_none_or(|p| !p.is_file()) {
            o.game = game.unwrap_or_default();
            o.data = data.unwrap_or_default();
            return Ok(Some(o));
        }
        o.game = game.ok_or(HELP)?;
        if o.verify {
            return Ok(Some(o));
        }
        o.data = data.ok_or("Choose a folder for saves with --data DIR")?;
        if o.resolution > 4 {
            return Err("Resolution must be 1..4".into());
        }
        if o.headless && frames.is_none() {
            return Err("Headless runs need --frames".into());
        }
        if o.explore.is_some() && !o.headless {
            return Err("--explore needs --headless".into());
        }
        o.frames = frames.unwrap_or(u64::MAX);
        Ok(Some(o))
    }

    fn bundled(dir: &Path) -> Option<(PathBuf, PathBuf)> {
        let rom = dir.join("dump").join("dso-usa.decrypted.3ds");
        rom.is_file().then(|| (rom, dir.join("user")))
    }
}

#[cfg(test)]
mod tests {
    use super::Options;
    use std::fs;

    #[test]
    fn finds_bundled_cartridge_beside_executable() {
        let dir = std::env::temp_dir().join(format!("yamanote-bundled-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dump")).unwrap();
        assert!(Options::bundled(&dir).is_none());
        let rom = dir.join("dump").join("dso-usa.decrypted.3ds");
        fs::write(&rom, b"stub").unwrap();
        assert_eq!(Options::bundled(&dir), Some((rom, dir.join("user"))));
        fs::remove_dir_all(&dir).unwrap();
    }
}
