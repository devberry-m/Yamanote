//! Player-configurable options persisted alongside save data in `settings.txt`.
use crate::Result;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
};

/// Tabs of the options menu.
pub const PAGES: [&str; 6] = ["Fixes", "Gameplay", "Audio", "Display", "Controls", "Debug"];
pub const FIXES: usize = 0;
const GAMEPLAY: usize = 1;
const AUDIO: usize = 2;
const DISPLAY: usize = 3;
const CONTROLS: usize = 4;
pub const DEBUG: usize = 5;

/// Playback speed multipliers corresponding to `Id::Fast`.
pub const FAST_SPEEDS: [f32; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0];

pub struct Choice {
    pub id: Id,
    pub page: usize,
    /// Identifier in `settings.txt` and `--option KEY=VALUE`.
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub values: &'static [&'static str],
    /// Index of the default value.
    pub start: u8,
}

macro_rules! choices {
    ($($id:ident $page:ident $key:literal $name:literal $values:expr, $start:literal, $about:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Id { $($id),* }
        pub const ALL: &[Choice] = &[$(Choice {
            id: Id::$id, page: $page, key: $key, name: $name, about: $about, values: $values, start: $start,
        }),*];
        static NOW: [AtomicU8; ALL.len()] = [$(AtomicU8::new($start)),*];
    };
}

const SWITCH: &[&str] = &["Off", "On"];
const MULTIPLIERS: &[&str] = &["1x", "1.5x", "2x", "3x"];

choices! {
    Rescue FIXES "rescue" "8th Day Rescue Fix" SWITCH, 1,
        "Restore Midori and Kaido to their 8th Day rescue battles.";
    CursedDance FIXES "cursed-dance" "Cursed Dance Text Fix" SWITCH, 1,
        "Fix Cursed Dance's description to say damage uses the target's HP.";
    Belberith FIXES "belberith" "Belberith Line Fix" SWITCH, 1,
        "Translate a battle line from Belberith left in Japanese.";
    FusionStats FIXES "fusion-stats" "Fusion Stat Fix" SWITCH, 1,
        "Stop fused demons from getting broken stats when a parent was weakened.";

    Difficulty GAMEPLAY "difficulty" "Difficulty" &["Default", "Easy", "Normal"], 0,
        "Use your save's difficulty, or override it with Easy or Normal.";
    Fights GAMEPLAY "fights" "Combat Damage" &["Default", "Easier", "Harder", "Very Hard"], 0,
        "Scale damage dealt and taken in battle across four presets.";
    Experience GAMEPLAY "experience" "EXP Multiplier" MULTIPLIERS, 0,
        "Multiply experience earned from battles.";
    Macca GAMEPLAY "macca" "Macca Multiplier" MULTIPLIERS, 0,
        "Multiply Macca earned from battles.";
    WeakDemons GAMEPLAY "weak-demons" "Full EXP From Weak Demons" SWITCH, 0,
        "Get full EXP no matter how low the enemy's level is.";
    FusionLimit GAMEPLAY "fusion-limit" "Fuse Above Your Level" SWITCH, 0,
        "Fuse demons whose level is higher than the protagonist's.";
    Compendium GAMEPLAY "compendium" "Compendium Cost" &["Default", "Half Price", "Free"], 0,
        "Lower Macca prices in the Compendium. Applies next time it opens.";
    VictoryCry GAMEPLAY "victory-cry" "7th Day Victory Cry" SWITCH, 0,
        "Guarantee Shiva with Victory Cry in the hard 7th Day Free Battle.";
    NewGamePlus GAMEPLAY "new-game-plus" "New Game+ Reward Cost" &["Default", "Free"], 0,
        "Make all Survivor Award bonuses cost 0 points. Applies next time it opens.";

    MusicDip AUDIO "music-dip" "Lower Music During Dialogue" &["Default", "Slightly", "Off"], 0,
        "Choose how much the music fades while characters speak.";
    Voices AUDIO "voices" "Balance Voice Volume" SWITCH, 0,
        "Lower voice clips that are too loud.";

    Screens DISPLAY "screens" "Screen Layout" &["Single Screen", "Side by Side"], 0,
        "Play on one widescreen display or show both 3DS screens. Shortcut: F1.";
    Column DISPLAY "column" "Side Panel" &["Right", "Left"], 0,
        "Place unit cards, demon stats, and the radar on the right or left. Shortcut: F2.";
    Beside DISPLAY "beside" "Side Borders" &["Ambient", "Black", "Dark Red"], 0,
        "Choose what fills the sides of 4:3 scenes.";
    Tall DISPLAY "tall-scenes" "Dual-Screen Scenes" &["Combined", "Split Panel"], 0,
        "Stack tall two-screen scenes into one image or place the top half beside it.";
    Pixels DISPLAY "pixels" "Scaling Filter" &["Smooth", "Sharp"], 0,
        "Choose smooth edges or sharp pixels.";
    Sharpness DISPLAY "sharpness" "Internal Resolution" &["1x", "2x", "3x", "4x"], 2,
        "Set 3D rendering sharpness. Takes effect after a restart.";
    FullScreen DISPLAY "full-screen" "Fullscreen" SWITCH, 0,
        "Switch between a window and fullscreen. Shortcut: F11.";

    Confirm CONTROLS "confirm" "Confirm Button" &["East (3DS)", "South"], 0,
        "Choose whether the East or South controller button confirms.";
    Fast CONTROLS "fast-forward" "Fast-Forward Speed" &["1x", "1.25x", "1.5x", "1.75x", "2x", "3x", "4x"], 4,
        "Set fast-forward speed. Hold Shift or Right Trigger, or press T to toggle.";

    DebugOverlay DEBUG "debug-overlay" "Debug Overlay" SWITCH, 0,
        "Show FPS, layout, screen state, and audio info on screen. Shortcut: F4.";
    ScreenshotSize DEBUG "screenshot-size" "Screenshot Size" &["Window Size", "1080p"], 0,
        "Choose screenshot resolution. Press F9, F12, or I to save a PNG.";
    VideoSize DEBUG "video-size" "Video Size" &["Window Size", "720p", "1080p"], 0,
        "Choose MP4 video resolution. Press F10 or O to start or stop recording.";
    CaptureOverlay DEBUG "capture-overlay" "Overlay in Captures" SWITCH, 1,
        "Show the debug overlay in screenshots and recorded videos.";
}

pub fn fast_speed() -> f32 {
    FAST_SPEEDS[get(Id::Fast).min(FAST_SPEEDS.len() - 1)]
}

pub fn get(id: Id) -> usize {
    NOW[id as usize].load(Ordering::Relaxed) as usize
}

pub fn on(id: Id) -> bool {
    get(id) > 0
}

pub fn set(id: Id, value: usize) {
    NOW[id as usize].store(value as u8, Ordering::Relaxed);
}

/// Cycles to the next or previous value.
pub fn turn(id: Id, forward: bool) {
    let count = ALL[id as usize].values.len();
    set(id, (get(id) + if forward { 1 } else { count - 1 }) % count);
}

/// Resets one tab to its default values.
pub fn reset(page: usize) {
    for c in ALL.iter().filter(|c| c.page == page) {
        set(c.id, c.start as usize);
    }
}

/// Resets every tab in the options menu to its default values.
pub fn reset_all() {
    for c in ALL {
        set(c.id, c.start as usize);
    }
}

/// Unmodified 3DS behavior for deterministic headless test runs: all fixes, gameplay tweaks, and audio tweaks off.
pub fn unmodified() {
    for c in ALL.iter().filter(|c| c.page <= AUDIO) {
        set(c.id, 0);
    }
}

/// Maps legacy value names from earlier builds or `settings.txt` files to their current equivalents.
fn legacy_alias<'a>(key: &str, value: &'a str) -> &'a str {
    match (key, value) {
        ("voices", "default" | "as recorded" | "as sold") => "Off",
        ("voices", "evened out") => "On",
        ("experience" | "macca", "default" | "as sold") => "1x",
        ("capture-overlay", "included") => "On",
        ("capture-overlay", "clean game") => "Off",
        ("music-dip", "reduced" | "a little lower") => "Slightly",
        ("music-dip", "stays up") => "Off",
        (_, "as sold" | "as chosen" | "as recorded") => "Default",
        (_, "x1") => "1x",
        (_, "x1.25") => "1.25x",
        (_, "x1.5") => "1.5x",
        (_, "x1.75") => "1.75x",
        (_, "x2") => "2x",
        (_, "x3") => "3x",
        (_, "x4") => "4x",
        ("compendium", "half") => "Half Price",
        ("new-game-plus", "all free") => "Free",
        ("screens", "one") => "Single Screen",
        ("screens", "both") => "Side by Side",
        ("beside", "dark copy" | "dimmed scene") => "Ambient",
        ("beside", "red") => "Dark Red",
        ("tall-scenes", "whole") => "Combined",
        ("tall-scenes", "lower half large") => "Split Panel",
        ("confirm", "right button") => "East (3DS)",
        ("confirm", "bottom button") => "South",
        _ => value,
    }
}

/// Parses comma-separated `key=value` pairs (case-insensitive, with legacy value compatibility).
pub fn choose(text: &str) -> Result<()> {
    for pair in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').ok_or("Expected key=value")?;
        let (key, value) = (key.trim(), value.trim());
        let choice = ALL
            .iter()
            .find(|c| c.key.eq_ignore_ascii_case(key))
            .ok_or_else(|| format!("Unknown option '{key}'"))?;
        let lower = value.to_ascii_lowercase();
        let target = legacy_alias(choice.key, &lower);
        let place = choice
            .values
            .iter()
            .position(|v| v.eq_ignore_ascii_case(target));
        let known = || choice.values.join(", ");
        set(
            choice.id,
            place.ok_or_else(|| format!("{key} must be one of: {}", known()))?,
        );
    }
    Ok(())
}

/// Takes `all`, `none`, or comma-separated fix keys; all other fixes turn off.
pub fn choose_fixes(text: &str) -> Result<()> {
    let words: Vec<_> = text.split(',').map(str::trim).collect();
    let fixes = || ALL.iter().filter(|c| c.page == FIXES);
    if let Some(w) = words
        .iter()
        .find(|w| !["all", "none", ""].contains(w) && !fixes().any(|c| c.key == **w))
    {
        let known: Vec<_> = fixes().map(|c| c.key).collect();
        return Err(format!("Unknown fix '{w}'. Available fixes: {}", known.join(", ")).into());
    }
    for c in fixes() {
        set(
            c.id,
            (words.contains(&"all") || words.contains(&c.key)) as usize,
        );
    }
    Ok(())
}

fn file(data: &Path) -> PathBuf {
    data.join("settings.txt")
}

/// Loads `key = value` lines from `settings.txt`; unrecognized lines are logged and skipped.
pub fn load(data: &Path) {
    let text = std::fs::read_to_string(file(data)).unwrap_or_default();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if let Err(e) = choose(line) {
            log::warn!("settings.txt: {e}");
        }
    }
}

pub fn save(data: &Path) {
    let text: String = ALL
        .iter()
        .map(|c| format!("{} = {}\n", c.key, c.values[get(c.id)]))
        .collect();
    if let Err(e) = std::fs::write(file(data), text) {
        log::warn!("Could not save settings: {e}");
    }
}

#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sound() {
        for (n, c) in ALL.iter().enumerate() {
            assert_eq!(c.id as usize, n);
            assert!((c.start as usize) < c.values.len(), "{}", c.key);
            assert_eq!(ALL.iter().filter(|o| o.key == c.key).count(), 1);
            // Values are separated by commas and key and value by an equals sign.
            for text in c.values.iter().chain([&c.key]) {
                assert!(!text.contains([',', '=']) && text.trim() == *text);
            }
            for banned in [
                "as sold",
                "as chosen",
                "as recorded",
                "evened out",
                "underflow",
                "clamping",
                "ducking",
                "pillarbox",
                "nearest-neighbor",
                "linear filtering",
            ] {
                assert!(
                    !c.name.to_ascii_lowercase().contains(banned)
                        && !c.about.to_ascii_lowercase().contains(banned)
                        && c.values
                            .iter()
                            .all(|v| !v.to_ascii_lowercase().contains(banned)),
                    "{} uses banned term '{banned}'",
                    c.key
                );
            }
            assert!(
                c.about.split_whitespace().count() <= 16,
                "{} description exceeds 16 words",
                c.key
            );
            assert_ne!(
                c.values,
                &["Default", "On"],
                "{} must use Off/On instead of Default/On",
                c.key
            );
            if c.page <= AUDIO && c.page != FIXES {
                assert_eq!(c.start, 0, "{} should start at Default/Off", c.key);
            }
        }
    }

    #[test]
    fn fast_forward_levels_match_spec() {
        let fast = &ALL[Id::Fast as usize];
        assert_eq!(
            fast.values,
            &["1x", "1.25x", "1.5x", "1.75x", "2x", "3x", "4x"]
        );
        assert_eq!(FAST_SPEEDS, [1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0]);
        assert_eq!(fast.values[fast.start as usize], "2x");
    }

    #[test]
    fn choices_survive_the_file_and_accept_legacy_aliases() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("yamanote-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        choose("voices=On, fights=Harder, experience=2x").unwrap();
        choose_fixes("rescue").unwrap();
        save(&dir);
        unmodified();
        assert_eq!(
            (
                get(Id::Voices),
                get(Id::Fights),
                get(Id::Experience),
                on(Id::Rescue)
            ),
            (0, 0, 0, false)
        );
        load(&dir);
        assert_eq!(
            (
                get(Id::Voices),
                get(Id::Fights),
                get(Id::Experience),
                on(Id::Rescue)
            ),
            (1, 2, 2, true)
        );
        assert!(!on(Id::Belberith));
        // Legacy aliases from older settings.txt files still parse cleanly.
        choose(
            "voices=evened out, compendium=half, new-game-plus=all free, fights=as sold, experience=Default, macca=Default, capture-overlay=Clean Game",
        )
        .unwrap();
        assert_eq!(
            (
                get(Id::Voices),
                get(Id::Compendium),
                get(Id::NewGamePlus),
                get(Id::Fights),
                get(Id::Experience),
                get(Id::Macca),
                get(Id::CaptureOverlay),
            ),
            (1, 1, 1, 0, 0, 0, 0)
        );
        choose("capture-overlay=Included").unwrap();
        assert!(on(Id::CaptureOverlay));
        assert!(choose("voices=loud").is_err() && choose("noise=on").is_err());
        assert!(choose_fixes("rescue,nonsense").is_err());
        reset_all();
        assert!(on(Id::Belberith) && get(Id::Compendium) == 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
