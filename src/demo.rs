//! Non-shipping local Demo Sandbox (`work/demo/`) for rapid combat, menu, and event testing.
//!
//! Keeps all 3DS save files strictly isolated inside `<data>/demo/user/savedata/` so the player's own
//! `<data>/user/savedata/` is never touched, and hides itself automatically whenever `work/demo/` is absent.
use crate::Result;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use zakuro_core::services::hid::{InputState, PadState as Pad};

const TITLE_ID: &str = "0004000000038800";
const SEED_REL: &str = "work/demo/savedata/0004000000038800";

/// How the Demo Sandbox should fast-forward through boot before interactive play begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoPlan {
    /// Seed Slot 1 is unmodified: skip intro and auto-load Slot 1 straight onto the `1st Day 10:00` City Map.
    AutoLoadCity,
    /// The tester saved custom progress inside `user/demo/`: skip intro straight to the Title menu.
    SkipToTitle,
}

/// Locates the local `work/demo/savedata/0004000000038800` seed directory when present on disk.
pub fn seed_dir() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..3 {
            if let Some(p) = cur {
                roots.push(p.to_path_buf());
                cur = p.parent();
            }
        }
    }
    roots.into_iter().find_map(|r| {
        let dir = r.join(SEED_REL);
        (dir.join("save0.dat").is_file() && dir.join("save_c.dat").is_file()).then_some(dir)
    })
}

pub fn available() -> bool {
    seed_dir().is_some()
}

/// Prepares `<root_data>/demo` from `seed` without touching `<root_data>/user`.
pub fn prepare_from(seed: &Path, root_data: &Path, reset: bool) -> Result<(PathBuf, DemoPlan)> {
    let demo_root = root_data.join("demo");
    if reset && demo_root.exists() {
        let backup = root_data.join("demo.before");
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        fs::rename(&demo_root, &backup)?;
    }
    let save_dir = demo_root.join("user").join("savedata").join(TITLE_ID);
    fs::create_dir_all(&save_dir)?;
    let slot0 = save_dir.join("save0.dat");
    let meta = demo_root.join("demo.txt");
    if !slot0.is_file() {
        for entry in fs::read_dir(seed)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                fs::copy(&path, save_dir.join(entry.file_name()))?;
            }
        }
        let digest = sha256_hex(&slot0)?;
        fs::write(&meta, format!("seed_save0 = {digest}\n"))?;
        return Ok((demo_root, DemoPlan::AutoLoadCity));
    }
    let expected = fs::read_to_string(&meta)
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("seed_save0 = "))
        .unwrap_or("")
        .trim()
        .to_string();
    let current = sha256_hex(&slot0)?;
    let plan = if !expected.is_empty() && current == expected {
        DemoPlan::AutoLoadCity
    } else {
        DemoPlan::SkipToTitle
    };
    Ok((demo_root, plan))
}

pub fn prepare(root_data: &Path, reset: bool) -> Result<(PathBuf, DemoPlan)> {
    let seed = seed_dir()
        .ok_or("Demo Sandbox seed save not found in work/demo/savedata/0004000000038800")?;
    prepare_from(&seed, root_data, reset)
}

/// Unthrottled boot input sequence for `frame` (`1..=max_boot_frame`), or `None` once interactive play begins.
pub fn boot_input(plan: DemoPlan, frame: u64) -> Option<InputState> {
    let end = match plan {
        DemoPlan::SkipToTitle => 465,
        DemoPlan::AutoLoadCity => 1085,
    };
    if frame > end {
        return None;
    }
    let mut input = InputState::default();
    if (300..305).contains(&frame) || (435..440).contains(&frame) {
        input.buttons |= Pad::START;
    } else if plan == DemoPlan::AutoLoadCity
        && ((600..605).contains(&frame)
            || (735..740).contains(&frame)
            || (870..875).contains(&frame)
            || (1005..1010).contains(&frame))
    {
        input.buttons |= Pad::A;
    }
    Some(input)
}

fn sha256_hex(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_demo_saves_detects_edits_and_resets_cleanly() {
        let tmp = std::env::temp_dir().join(format!("yamanote-demo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let seed = tmp.join("seed");
        let root = tmp.join("user_root");
        let personal = root.join("user/savedata").join(TITLE_ID);
        fs::create_dir_all(&seed).unwrap();
        fs::create_dir_all(&personal).unwrap();
        fs::write(personal.join("save0.dat"), b"personal-save").unwrap();
        fs::write(seed.join("save0.dat"), b"demo-seed-slot0").unwrap();
        fs::write(seed.join("save_c.dat"), b"demo-seed-common").unwrap();

        let (demo_dir, plan) = prepare_from(&seed, &root, false).unwrap();
        assert_eq!(plan, DemoPlan::AutoLoadCity);
        assert_eq!(
            fs::read(personal.join("save0.dat")).unwrap(),
            b"personal-save"
        );
        let demo_slot0 = demo_dir
            .join("user/savedata")
            .join(TITLE_ID)
            .join("save0.dat");
        assert_eq!(fs::read(&demo_slot0).unwrap(), b"demo-seed-slot0");

        // Simulating a user saving inside Demo Sandbox switches subsequent boots to Title screen.
        fs::write(&demo_slot0, b"user-modified-demo-save").unwrap();
        let (_, plan2) = prepare_from(&seed, &root, false).unwrap();
        assert_eq!(plan2, DemoPlan::SkipToTitle);

        // Resetting backs up user/demo -> user/demo.before and restores AutoLoadCity.
        let (_, plan3) = prepare_from(&seed, &root, true).unwrap();
        assert_eq!(plan3, DemoPlan::AutoLoadCity);
        assert_eq!(fs::read(&demo_slot0).unwrap(), b"demo-seed-slot0");
        assert!(root.join("demo.before").is_dir());
        assert_eq!(
            fs::read(personal.join("save0.dat")).unwrap(),
            b"personal-save"
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
