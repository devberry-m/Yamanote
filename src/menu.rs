//! The options overlay, on-screen diagnostic HUD, and transient capture badges.
//! All layout coordinates live in a 240-high virtual canvas.
use crate::{
    layout::LayoutDiag,
    settings::{self, Choice, ALL, DEBUG, PAGES},
};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::time::{Duration, Instant};
use zakuro_core::services::hid::PadState as Pad;

const MEDIUM: &[u8] = include_bytes!("../assets/fonts/BarlowCondensed-Medium.ttf");
const STRONG: &[u8] = include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf");

const LEFT: f32 = 24.;
const TABS: f32 = 30.;
const ROWS: f32 = 52.;
const ROW: f32 = 14.;
/// Where the values column begins, and how wide it is between its left and right arrows.
const VALUES: f32 = 276.;
const VALUE: f32 = 123.;
const ARROW: f32 = 3.5;
const ABOUT: f32 = 184.;
const HINTS: f32 = 229.;

const WHITE: [u8; 3] = [255, 255, 255];
const PALE: [u8; 3] = [205, 190, 193];
const FAINT: [u8; 3] = [150, 128, 132];
const RED: [u8; 3] = [214, 22, 48];
const MINT: [u8; 3] = [155, 238, 185];

/// Initial hold delay before directional repeat, and repeat interval after that.
const WAIT: Duration = Duration::from_millis(350);
const AGAIN: Duration = Duration::from_millis(90);
const REPEATS: Pad = Pad::UP.union(Pad::DOWN).union(Pad::LEFT).union(Pad::RIGHT);

/// Immediate commands triggered from action rows on the `Debug` tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuAction {
    #[default]
    None,
    TakeScreenshot,
    ToggleVideo,
    EnterDemo,
    ResetDemo,
    ExitDemo,
}

/// Live runtime state reflected by action rows on the `Debug` tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuContext {
    pub recording_secs: Option<u64>,
    pub demo_available: bool,
    pub in_demo: bool,
}

enum Entry {
    Setting(&'static Choice),
    Action {
        action: MenuAction,
        name: &'static str,
        value: String,
        about: &'static str,
    },
}

pub struct Menu {
    page: usize,
    row: usize,
    /// Inputs already down when opening, including a tilted stick.
    blocked: Pad,
    swapped: bool,
    /// What was held the last time, and when a held direction counts again.
    held: Pad,
    due: Instant,
    ctx: MenuContext,
    pending: MenuAction,
    /// Whether the picture has to be drawn again.
    pub fresh: bool,
}

/// Interactive hit-test region of the menu.
#[derive(Debug, PartialEq)]
enum Spot {
    Tab(usize),
    /// `(row_index, clicked_left_arrow, clicked_value_area)`
    Row(usize, bool, bool),
}

impl Menu {
    pub fn new(held: Pad) -> Self {
        Self {
            page: 0,
            row: 0,
            blocked: held,
            swapped: settings::on(settings::Id::Confirm),
            held: Pad::empty(),
            due: Instant::now(),
            ctx: MenuContext::default(),
            pending: MenuAction::None,
            fresh: true,
        }
    }

    pub fn set_context(&mut self, ctx: MenuContext) {
        if self.ctx != ctx {
            self.ctx = ctx;
            let len = self.entries().len();
            if self.row >= len && len > 0 {
                self.row = len - 1;
            }
            self.fresh = true;
        }
    }

    pub fn take_action(&mut self) -> MenuAction {
        std::mem::take(&mut self.pending)
    }

    fn entries(&self) -> Vec<Entry> {
        let mut list: Vec<Entry> = ALL
            .iter()
            .filter(|c| c.page == self.page)
            .map(Entry::Setting)
            .collect();
        if self.page == DEBUG {
            list.push(Entry::Action {
                action: MenuAction::TakeScreenshot,
                name: "Save Screenshot",
                value: "[ Save PNG ]".into(),
                about: "Save the current game screen to user/captures/. Shortcuts: F9, F12, or I.",
            });
            let rec_val = match self.ctx.recording_secs {
                Some(s) => format!("[ Stop {}:{:02} ]", s / 60, s % 60),
                None => "[ Start MP4 ]".into(),
            };
            list.push(Entry::Action {
                action: MenuAction::ToggleVideo,
                name: "Video Recording",
                value: rec_val,
                about: "Start or stop MP4 video and audio recording. Shortcuts: F10 or O.",
            });
            if self.ctx.demo_available {
                if !self.ctx.in_demo {
                    list.push(Entry::Action {
                        action: MenuAction::EnterDemo,
                        name: "Demo Sandbox",
                        value: "[ Launch Day 1 ]".into(),
                        about:
                            "Open the isolated Day 1 10:00 test save without touching your saves.",
                    });
                } else {
                    list.push(Entry::Action {
                        action: MenuAction::ResetDemo,
                        name: "Reset Demo Save",
                        value: "[ Restore Day 1 ]".into(),
                        about: "Restore the clean Day 1 10:00 seed save inside user/demo/.",
                    });
                    list.push(Entry::Action {
                        action: MenuAction::ExitDemo,
                        name: "Exit Demo Sandbox",
                        value: "[ Return to Saves ]".into(),
                        about: "Leave the Demo Sandbox and reboot with your personal saves.",
                    });
                }
            }
        }
        list
    }

    fn turn_page(&mut self, to: usize) {
        (self.page, self.row) = (to % PAGES.len(), 0);
    }

    /// Processes current pad state. Returns `false` when the menu should close.
    pub fn step(&mut self, held: Pad, now: Instant) -> bool {
        let swapped = settings::on(settings::Id::Confirm);
        if self.swapped != swapped {
            // The button that chose the other mapping may now read as Back.
            self.blocked |= Pad::A | Pad::B;
            self.swapped = swapped;
        }
        self.blocked &= held;
        let held = held & !self.blocked;
        let mut new = held & !self.held;
        if new.intersects(REPEATS) {
            self.due = now + WAIT;
        } else if held.intersects(REPEATS) && now >= self.due {
            new |= held & REPEATS;
            self.due = now + AGAIN;
        }
        self.held = held;
        if new.is_empty() {
            return true;
        }
        self.fresh = true;
        let entries = self.entries();
        match new {
            n if n.contains(Pad::B) => return false,
            n if n.contains(Pad::R) => self.turn_page(self.page + 1),
            n if n.contains(Pad::L) => self.turn_page(self.page + PAGES.len() - 1),
            n if n.contains(Pad::UP) => self.row = (self.row + entries.len() - 1) % entries.len(),
            n if n.contains(Pad::DOWN) => self.row = (self.row + 1) % entries.len(),
            n if n.contains(Pad::LEFT) => {
                if let Entry::Setting(c) = &entries[self.row] {
                    settings::turn(c.id, false);
                }
            }
            n if n.intersects(Pad::RIGHT | Pad::A) => match &entries[self.row] {
                Entry::Setting(c) => settings::turn(c.id, true),
                Entry::Action { action, .. } if n.contains(Pad::A) => {
                    self.pending = *action;
                    return false;
                }
                Entry::Action { .. } => (),
            },
            n if n.contains(Pad::X) => settings::reset(self.page),
            n if n.contains(Pad::Y) => settings::reset_all(),
            _ => (),
        }
        true
    }

    fn tab_positions(width: f32) -> [(f32, f32); PAGES.len()] {
        let p = Paper::new(width, 3.);
        let widths: [f32; PAGES.len()] = std::array::from_fn(|i| p.width(STRONG, PAGES[i], 12.));
        let total: f32 = widths.iter().sum();
        let right = width - LEFT;
        let gap = ((right - LEFT - total) / (PAGES.len() - 1) as f32).max(8.);
        let mut x = LEFT;
        std::array::from_fn(|i| {
            let start = x;
            x += widths[i] + gap;
            (start, widths[i])
        })
    }

    fn spot(&self, width: f32, x: f32, y: f32) -> Option<Spot> {
        if (TABS - 4. ..TABS + 14.).contains(&y) && x >= LEFT - 4. {
            let tabs = Self::tab_positions(width);
            for (n, &(tx, tw)) in tabs.iter().enumerate() {
                if (tx - 6. ..=tx + tw + 6.).contains(&x) {
                    return Some(Spot::Tab(n));
                }
            }
            return None;
        }
        let n = ((y - ROWS) / ROW).floor();
        let inside = n >= 0. && (n as usize) < self.entries().len();
        (inside && (LEFT - 6. ..VALUES + VALUE + 6.).contains(&x)).then(|| {
            Spot::Row(
                n as usize,
                (VALUES - ARROW..VALUES + VALUE / 3.).contains(&x),
                (VALUES - ARROW..VALUES + VALUE + 6.).contains(&x),
            )
        })
    }

    /// Mouse hover or left-click at virtual coordinates `(x, y)`. Returns `false` if an action closed the menu.
    pub fn point(&mut self, width: f32, x: f32, y: f32, pressed: bool) -> bool {
        match self.spot(width, x, y) {
            Some(Spot::Tab(n)) if pressed => self.turn_page(n),
            Some(Spot::Row(n, back, on_value)) => {
                let was_selected = self.row == n;
                if was_selected && !pressed {
                    return true;
                }
                self.row = n;
                if pressed {
                    let entries = self.entries();
                    match &entries[n] {
                        Entry::Setting(c) => settings::turn(c.id, !back),
                        Entry::Action { action, .. } if was_selected || on_value => {
                            self.pending = *action;
                            self.fresh = true;
                            return false;
                        }
                        Entry::Action { .. } => (),
                    }
                }
            }
            _ => return true,
        }
        self.fresh = true;
        true
    }

    /// Renders the RGBA menu overlay: `(pixels, width, height)`.
    pub fn draw(&self, width: f32, scale: f32, pad: bool) -> (Vec<u8>, u32, u32) {
        let mut p = Paper::new(width, scale);
        p.fill([0., 0., width, 240.], [14, 2, 5], 0.94, 0.94);
        let title = if self.ctx.in_demo {
            "OPTIONS  (DEMO SANDBOX)"
        } else {
            "OPTIONS"
        };
        p.text(STRONG, title, LEFT, 21., 17., WHITE);
        let right = width - LEFT;
        let tabs = Self::tab_positions(width);
        for (n, name) in PAGES.iter().enumerate() {
            let (x, _) = tabs[n];
            let colour = if n == self.page { WHITE } else { FAINT };
            let label_w = p.text(STRONG, name, x, TABS + 9., 12., colour);
            if n == self.page {
                p.fill([x, TABS + 13., label_w, 1.6], RED, 1., 1.);
            }
        }
        p.fill(
            [LEFT, TABS + 14.6, right - LEFT, 0.5],
            [120, 40, 52],
            1.,
            1.,
        );
        let entries = self.entries();
        for (n, entry) in entries.iter().enumerate() {
            let y = ROWS + n as f32 * ROW;
            let chosen = n == self.row;
            if chosen {
                p.fill(
                    [LEFT - 6., y, right - LEFT + 12., ROW],
                    [190, 10, 40],
                    1.,
                    0.15,
                );
            }
            let name_col = if chosen { WHITE } else { PALE };
            let middle = VALUES + VALUE / 2.;
            match entry {
                Entry::Setting(c) => {
                    p.text(MEDIUM, c.name, LEFT, y + 10.2, 11.5, name_col);
                    let now = settings::get(c.id);
                    let colour = match () {
                        _ if chosen => WHITE,
                        _ if now != c.start as usize => [255, 120, 130],
                        _ => PALE,
                    };
                    let text = c.values[now];
                    let x = middle - p.width(STRONG, text, 11.5) / 2.;
                    p.text(STRONG, text, x, y + 10.2, 11.5, colour);
                    if chosen {
                        p.arrow(VALUES, y + ROW / 2., -ARROW, WHITE);
                        p.arrow(VALUES + VALUE, y + ROW / 2., ARROW, WHITE);
                    }
                }
                Entry::Action { name, value, .. } => {
                    p.text(MEDIUM, name, LEFT, y + 10.2, 11.5, name_col);
                    let colour = if chosen { MINT } else { [220, 175, 182] };
                    let x = middle - p.width(STRONG, value, 11.2) / 2.;
                    p.text(STRONG, value, x, y + 10.2, 11.2, colour);
                }
            }
        }
        p.fill(
            [LEFT - 6., ABOUT, right - LEFT + 12., 37.],
            [44, 8, 14],
            0.95,
            0.95,
        );
        p.fill([LEFT - 6., ABOUT, 1.6, 37.], RED, 1., 1.);
        let about = match &entries[self.row] {
            Entry::Setting(c) => c.about,
            Entry::Action { about, .. } => about,
        };
        let lines = p.lines(MEDIUM, about, 10.5, right - LEFT);
        let first_y = ABOUT + (37. - (lines.len() as f32 - 1.) * 11.) / 2. + 2.6;
        for (n, line) in lines.iter().enumerate() {
            p.text(MEDIUM, line, LEFT, first_y + n as f32 * 11., 10.5, PALE);
        }
        let mut x = LEFT;
        for hint in hints(pad) {
            x += p.text(MEDIUM, hint, x, HINTS + 4., 9.5, FAINT) + 14.;
        }
        (p.pixels, p.w, p.h)
    }
}

fn hints(pad: bool) -> [&'static str; 5] {
    match (pad, settings::on(settings::Id::Confirm)) {
        (false, _) => [
            "Q / E  Tab",
            "Arrows / Enter  Select",
            "X  Reset Tab",
            "C  Restore Defaults",
            "Esc  Close",
        ],
        (true, swapped) => [
            "LB / RB  Tab",
            if swapped {
                "D-Pad / South  Select"
            } else {
                "D-Pad / East  Select"
            },
            "North  Reset Tab",
            "West  Restore Defaults",
            if swapped {
                "East  Close"
            } else {
                "South  Close"
            },
        ],
    }
}

/// Live telemetry displayed by the Debug Info Overlay (`F4`) so screenshots and videos self-document issues.
pub struct DebugInfo<'a> {
    pub frame: u64,
    pub fps: f32,
    pub frame_ms: f32,
    pub speed: f32,
    pub speed_mode: &'static str,
    pub res_scale: u32,
    pub win_size: (u32, u32),
    pub view_tag: &'static str,
    pub in_demo: bool,
    pub layout: LayoutDiag,
    pub top_draws: usize,
    pub bottom_draws: usize,
    pub pieces: usize,
    pub game_screen: u8,
    pub game_next: u8,
    pub battle_id: Option<u16>,
    pub audio_samples: usize,
    pub audio_peak: u16,
    pub audio_rms: f32,
    pub audio_queue_ms: u32,
    pub audio_state: &'a str,
}

fn game_screen_label(id: u8) -> &'static str {
    match id {
        0 => "Title",
        1 => "Story",
        2 => "Battle",
        3 => "City",
        5 => "Fusion",
        7 => "Teams",
        9 => "COMP",
        10 => "Auction",
        11 => "Mail",
        12 => "Names",
        16 => "Credits",
        17 => "Config",
        19 => "Profiles",
        20..=46 => "DayCard",
        47 => "Compend",
        48 => "NG+",
        50..=56 => "Ending",
        0xff => "None",
        _ => "Scene",
    }
}

/// Renders the compact 4-line Debug Info Overlay card in the upper-left corner.
pub fn debug_overlay(info: &DebugInfo<'_>, width: f32, scale: f32) -> (Vec<u8>, u32, u32) {
    let mut p = Paper::new(width, scale);
    let spd_tag = if info.speed_mode.is_empty() {
        format!("{:.2}x", info.speed)
    } else {
        format!("{:.2}x {}", info.speed, info.speed_mode)
    };
    let demo_tag = if info.in_demo { "  |  DEMO" } else { "" };
    let line1 = format!(
        "F {:06}  |  {:4.1} FPS ({:.1}ms)  |  SPD {}  |  {}x {}x{} {}{}",
        info.frame,
        info.fps,
        info.frame_ms,
        spd_tag,
        info.res_scale,
        info.win_size.0,
        info.win_size.1,
        info.view_tag,
        demo_tag
    );
    let yn = |b: bool| if b { 'Y' } else { 'N' };
    let line2 = format!(
        "LAYOUT raw={:?} eff={:?}  |  bg={} 3D={}  |  clk={} hlp={} trn={} mem={}",
        info.layout.raw_top,
        info.layout.eff_top,
        info.layout.backdrop,
        yn(info.layout.bottom_3d),
        info.layout.clock,
        yn(info.layout.help),
        yn(info.layout.turn),
        info.layout.members
    );
    let next_str = if info.game_next == 0xff {
        "-".to_string()
    } else {
        format!("{}({})", info.game_next, game_screen_label(info.game_next))
    };
    let btl_str = info
        .battle_id
        .filter(|&b| b != 0xffff)
        .map_or_else(|| "-".to_string(), |b| b.to_string());
    let line3 = format!(
        "DRAWS top={} bot={} quads={}  |  GAME scr={}({}) next={} btl={}",
        info.top_draws,
        info.bottom_draws,
        info.pieces,
        info.game_screen,
        game_screen_label(info.game_screen),
        next_str,
        btl_str
    );
    let audio_str = if info.audio_peak == 0 {
        "SILENT (-inf dB)".to_string()
    } else {
        let pct = (info.audio_peak as f32 / 32768. * 100.).clamp(0., 100.);
        let db = 20. * (info.audio_peak as f32 / 32768.).max(1e-5).log10();
        format!("pk={db:+.1}dB ({pct:.0}%)")
    };
    let rms_pct = (info.audio_rms / 32768. * 100.).clamp(0., 100.);
    let line4 = format!(
        "AUDIO {} rms={:.0}%  |  queue={}ms {} ({} smp)",
        audio_str, rms_pct, info.audio_queue_ms, info.audio_state, info.audio_samples
    );

    let rows = [&line1, &line2, &line3, &line4];
    let font_size = 8.4;
    let max_w = rows
        .iter()
        .map(|s| p.width(STRONG, s, font_size))
        .fold(0f32, f32::max);
    let box_w = (max_w + 13.).min(width - 10.);
    let box_h = 44.5;
    p.fill([5., 5., box_w, box_h], [10, 2, 5], 0.84, 0.78);
    p.fill([5., 5., 1.5, box_h], RED, 1., 1.);
    for (i, text) in rows.iter().enumerate() {
        let colour = if i == 0 { WHITE } else { PALE };
        p.text(
            if i == 0 { STRONG } else { MEDIUM },
            text,
            11.,
            14.2 + i as f32 * 10.1,
            font_size,
            colour,
        );
    }
    (p.pixels, p.w, p.h)
}

/// Renders non-captured live HUD chrome: transient toast notifications, the pulsing `REC M:SS` badge,
/// and the bottom-right `▶▶ 1.5x` fast-forward indicator.
pub fn hud_chrome(
    rec_secs: Option<u64>,
    fast_label: Option<&str>,
    notice: Option<&str>,
    below_debug: bool,
    width: f32,
    scale: f32,
) -> Option<(Vec<u8>, u32, u32)> {
    if rec_secs.is_none() && fast_label.is_none() && notice.is_none() {
        return None;
    }
    let mut p = Paper::new(width, scale);
    if let Some(text) = notice {
        let y = if below_debug { 53. } else { 6. };
        let wide = p.width(STRONG, text, 10.5);
        p.fill([6., y, wide + 13.6, 15.5], [14, 2, 5], 0.90, 0.90);
        p.fill([6., y, 1.6, 15.5], RED, 1., 1.);
        p.text(STRONG, text, 13.6, y + 10.8, 10.5, WHITE);
    }
    let mut right_x = width - 4.5;
    let bh = 14.0;
    let by = 222.5;
    let cy = by + bh / 2.;
    let rim = 0.67;
    if let Some(speed) = fast_label {
        let tw = p.width(STRONG, speed, 10.2);
        let pad_x = 5.0;
        let icon_w = 7.0;
        let gap = 3.2;
        let bw = pad_x + icon_w + gap + tw + pad_x;
        let bx = (right_x - bw).max(4.5);
        p.fill([bx, by, bw, bh], [175, 42, 62], 0.88, 0.88);
        p.fill(
            [bx + rim, by + rim, bw - 2. * rim, bh - 2. * rim],
            [16, 3, 7],
            0.92,
            0.92,
        );
        p.arrow(bx + pad_x, cy, 3.3, [245, 56, 76]);
        p.arrow(bx + pad_x + 3.7, cy, 3.3, [245, 56, 76]);
        p.text(
            STRONG,
            speed,
            bx + pad_x + icon_w + gap,
            cy + 3.3,
            10.2,
            WHITE,
        );
        right_x = bx - 4.0;
    }
    if let Some(secs) = rec_secs {
        let label = format!("REC {}:{:02}", secs / 60, secs % 60);
        let tw = p.width(STRONG, &label, 10.0);
        let bw = tw + 18.0;
        let bx = (right_x - bw).max(4.5);
        p.fill([bx, by, bw, bh], [175, 42, 62], 0.88, 0.88);
        p.fill(
            [bx + rim, by + rim, bw - 2. * rim, bh - 2. * rim],
            [16, 3, 7],
            0.92,
            0.92,
        );
        let dot_col = if secs % 2 == 0 {
            [245, 38, 56]
        } else {
            [115, 24, 34]
        };
        p.dot(bx + 7.2, cy, 2.8, dot_col);
        p.text(STRONG, &label, bx + 13.0, cy + 3.2, 10.0, WHITE);
    }
    Some((p.pixels, p.w, p.h))
}

/// Software RGBA surface mapped to a 240-high virtual coordinate system.
pub struct Paper {
    pixels: Vec<u8>,
    w: u32,
    h: u32,
    scale: f32,
}

impl Paper {
    fn new(width: f32, scale: f32) -> Self {
        let (w, h) = (
            (width * scale).round() as u32,
            (240. * scale).round() as u32,
        );
        Self {
            pixels: vec![0; (w * h * 4) as usize],
            w,
            h,
            scale,
        }
    }

    /// Blends `colour` over pixel `(x, y)` with alpha `cover` (`0..=1`).
    fn blend(&mut self, x: i32, y: i32, [r, g, b]: [u8; 3], cover: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let at = (y as usize * self.w as usize + x as usize) * 4;
        let p = &mut self.pixels[at..at + 4];
        let under = p[3] as f32 / 255. * (1. - cover);
        let all = cover + under;
        if all > 0. {
            for (old, new) in p.iter_mut().zip([r, g, b]) {
                *old = ((new as f32 * cover + *old as f32 * under) / all).round() as u8;
            }
            p[3] = (all * 255.).round() as u8;
        }
    }

    /// Draws a horizontal alpha-gradient rectangle from `left` opacity to `right` opacity.
    fn fill(&mut self, [x, y, w, h]: [f32; 4], colour: [u8; 3], left: f32, right: f32) {
        let at = |v: f32| (v * self.scale).round() as i32;
        let (from, to) = (at(x), at(x + w));
        let span = (to - from).max(1) as f32;
        for py in at(y)..at(y + h).max(at(y) + 1) {
            for px in from..to {
                let part = (px - from) as f32 / span;
                self.blend(px, py, colour, left + (right - left) * part);
            }
        }
    }

    /// Draws a small anti-aliased circle centered at `(x, y)` with virtual radius `r`.
    fn dot(&mut self, x: f32, y: f32, r: f32, colour: [u8; 3]) {
        let (cx, cy, rad) = (x * self.scale, y * self.scale, r * self.scale);
        let reach = rad.ceil() as i32 + 1;
        for py in -reach..=reach {
            for px in -reach..=reach {
                let dist = ((px as f32 + 0.5).hypot(py as f32 + 0.5)) - rad;
                let cover = (0.5 - dist).clamp(0., 1.);
                if cover > 0. {
                    self.blend(cx as i32 + px, cy as i32 + py, colour, cover);
                }
            }
        }
    }

    /// Draws a small anti-aliased triangle pointing left or right, with tip `size` from `x`.
    fn arrow(&mut self, x: f32, y: f32, size: f32, colour: [u8; 3]) {
        let (x, y, size) = (x * self.scale, y * self.scale, size * self.scale);
        let reach = size.abs().ceil() as i32;
        for py in -reach..=reach {
            for px in -reach..=reach {
                let inside = (0..16)
                    .filter(|n| {
                        let dx = px as f32 + (n % 4) as f32 / 4. + 0.125;
                        let dy = py as f32 + (n / 4) as f32 / 4. + 0.125;
                        let along = dx * size.signum();
                        along >= 0. && along + dy.abs() * 1.1 <= size.abs()
                    })
                    .count();
                if inside > 0 {
                    let (px, py) = (x as i32 + px, y as i32 + py);
                    self.blend(px, py, colour, inside as f32 / 16.);
                }
            }
        }
    }

    fn width(&self, font: &[u8], text: &str, size: f32) -> f32 {
        let font = FontRef::try_from_slice(font).expect("bundled font");
        let font = font.as_scaled(PxScale::from(size * self.scale));
        let mut last = None;
        let mut x = 0.;
        for c in text.chars() {
            let id = font.glyph_id(c);
            x += last.map_or(0., |l| font.kern(l, id)) + font.h_advance(id);
            last = Some(id);
        }
        x / self.scale
    }

    /// Renders a single line of text with baseline at `y` and returns its virtual width.
    fn text(&mut self, font: &[u8], text: &str, x: f32, y: f32, size: f32, colour: [u8; 3]) -> f32 {
        let font = FontRef::try_from_slice(font).expect("bundled font");
        let font = font.as_scaled(PxScale::from(size * self.scale));
        let (mut at, y) = (x * self.scale, (y * self.scale).round());
        let mut last = None;
        for c in text.chars() {
            let id = font.glyph_id(c);
            at += last.map_or(0., |l| font.kern(l, id));
            let glyph = id.with_scale_and_position(font.scale(), ab_glyph::point(at, y));
            if let Some(shape) = font.outline_glyph(glyph) {
                let corner = shape.px_bounds().min;
                shape.draw(|dx, dy, cover| {
                    let (px, py) = (corner.x as i32 + dx as i32, corner.y as i32 + dy as i32);
                    self.blend(px, py, colour, cover.min(1.));
                });
            }
            at += font.h_advance(id);
            last = Some(id);
        }
        at / self.scale - x
    }

    /// Word-wraps `text` to lines of at most `width`.
    fn lines(&self, font: &[u8], text: &str, size: f32, width: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let last = lines.last_mut().expect("at least one line");
            let longer = match last.is_empty() {
                true => word.to_string(),
                false => format!("{last} {word}"),
            };
            if last.is_empty() || self.width(font, &longer, size) <= width {
                *last = longer;
            } else {
                lines.push(word.to_string());
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 240. * 16. / 9.;

    #[test]
    fn everything_fits() {
        let p = Paper::new(WIDTH, 3.);
        const { assert!(TABS + 14.6 < ROWS && VALUES + VALUE + ARROW < WIDTH - LEFT + 6.) };
        let tabs = Menu::tab_positions(WIDTH);
        let (last_x, last_w) = tabs[PAGES.len() - 1];
        assert!(
            last_x + last_w <= WIDTH - LEFT + 0.5,
            "rightmost tab overflows header"
        );
        for i in 0..PAGES.len() - 1 {
            assert!(
                tabs[i].0 + tabs[i].1 + 8. <= tabs[i + 1].0 + 0.1,
                "tabs {} and {} overlap",
                PAGES[i],
                PAGES[i + 1]
            );
        }
        for (n, page) in PAGES.iter().enumerate() {
            let mut m = Menu::new(Pad::empty());
            m.set_context(MenuContext {
                recording_secs: Some(75),
                demo_available: true,
                in_demo: true,
            });
            m.turn_page(n);
            let entries = m.entries();
            assert!(
                !entries.is_empty() && ROWS + entries.len() as f32 * ROW <= ABOUT,
                "{page} rows overflow"
            );
            for entry in entries {
                if let Entry::Action {
                    name, value, about, ..
                } = entry
                {
                    assert!(LEFT + p.width(MEDIUM, name, 11.5) < VALUES - 6., "{name}");
                    assert!(p.width(STRONG, &value, 11.2) < VALUE - 8., "{value}");
                    assert!(
                        p.lines(MEDIUM, about, 10.5, WIDTH - 2. * LEFT).len() <= 3,
                        "{about}"
                    );
                }
            }
        }
        for pad in [false, true] {
            let wide: f32 = hints(pad)
                .iter()
                .map(|h| p.width(MEDIUM, h, 9.5) + 14.)
                .sum();
            assert!(wide - 14. < WIDTH - 2. * LEFT, "{wide}");
        }
        for c in ALL {
            let name = p.width(MEDIUM, c.name, 11.5);
            assert!(LEFT + name < VALUES - 6., "{}", c.name);
            assert!(
                p.lines(MEDIUM, c.about, 10.5, WIDTH - 2. * LEFT).len() <= 3,
                "{}",
                c.about
            );
            for v in c.values {
                assert!(p.width(STRONG, v, 11.5) < VALUE - 12., "{v}");
            }
        }
    }

    #[test]
    fn held_inputs_wait_for_release() {
        let _guard = settings::TEST_LOCK.lock().unwrap();
        let start = Instant::now();
        let mut m = Menu::new(Pad::all());
        settings::reset(settings::FIXES);
        for time in [start, start + WAIT, start + WAIT + AGAIN] {
            assert!(m.step(Pad::RIGHT, time));
            assert!(settings::on(settings::Id::Rescue));
        }
        m.step(Pad::empty(), start + WAIT + AGAIN);
        m.step(Pad::RIGHT, start + WAIT + AGAIN);
        assert!(!settings::on(settings::Id::Rescue));
        settings::reset(settings::FIXES);
    }

    #[test]
    fn remapping_and_arrow_clicks() {
        let _guard = settings::TEST_LOCK.lock().unwrap();
        let now = Instant::now();
        for swapped in [0, 1] {
            settings::set(settings::Id::Confirm, swapped);
            let mut m = Menu::new(Pad::empty());
            m.turn_page(4);
            assert!(m.step(Pad::A, now));
            assert_eq!(settings::get(settings::Id::Confirm), 1 - swapped);
            assert!(m.step(Pad::B, now));
            assert!(m.step(Pad::B, now + WAIT));
            assert!(m.step(Pad::empty(), now + WAIT));
            assert!(!m.step(Pad::B, now + WAIT));
        }
        let mut m = Menu::new(Pad::empty());
        m.turn_page(1);
        settings::set(settings::Id::Difficulty, 0);
        assert!(m.point(WIDTH, VALUES - 2., ROWS + ROW / 2., true));
        assert_eq!(settings::get(settings::Id::Difficulty), 2);
        assert!(m.point(WIDTH, VALUES + VALUE + 2., ROWS + ROW / 2., true));
        assert_eq!(settings::get(settings::Id::Difficulty), 0);

        // Debug tab action row: clicking label when unselected selects first; clicking button triggers.
        let mut dm = Menu::new(Pad::empty());
        dm.turn_page(DEBUG);
        assert!(dm.point(WIDTH, LEFT + 10., ROWS + 4. * ROW + ROW / 2., true));
        assert_eq!(dm.row, 4);
        assert_eq!(dm.take_action(), MenuAction::None);
        assert!(!dm.point(WIDTH, VALUES + 20., ROWS + 4. * ROW + ROW / 2., true));
        assert_eq!(dm.take_action(), MenuAction::TakeScreenshot);

        // Pressing A triggers action row and closes the menu cleanly.
        let mut dm2 = Menu::new(Pad::empty());
        dm2.turn_page(DEBUG);
        dm2.row = 4;
        assert!(!dm2.step(Pad::A, now));
        assert_eq!(dm2.take_action(), MenuAction::TakeScreenshot);
    }

    #[test]
    fn it_can_be_steered() {
        let _guard = settings::TEST_LOCK.lock().unwrap();
        let start = Instant::now();
        let mut m = Menu::new(Pad::A);
        assert!(m.step(Pad::A, start) && m.step(Pad::empty(), start));
        assert!(m.step(Pad::DOWN, start) && m.row == 1);
        assert!(m.step(Pad::DOWN, start + WAIT / 2) && m.row == 1);
        assert!(m.step(Pad::DOWN, start + WAIT) && m.row == 2);
        assert!(m.step(Pad::L, start + WAIT) && m.page == PAGES.len() - 1 && m.row == 0);
        settings::set(settings::Id::Rescue, 0);
        settings::set(settings::Id::Fights, 2);
        assert!(m.step(Pad::Y, start + WAIT + AGAIN));
        assert!(settings::on(settings::Id::Rescue));
        assert_eq!(settings::get(settings::Id::Fights), 0);
        assert!(!m.step(Pad::B, start + WAIT + AGAIN));
        assert_eq!(m.spot(WIDTH, LEFT + 1., TABS), Some(Spot::Tab(0)));
        assert_eq!(
            m.spot(WIDTH, VALUES + 2., ROWS + 1.),
            Some(Spot::Row(0, true, true))
        );
        assert_eq!(
            m.spot(WIDTH, LEFT, ROWS + ROW * 1.5),
            Some(Spot::Row(1, false, false))
        );
        assert_eq!(m.spot(WIDTH, LEFT, 230.), None);
    }

    #[test]
    fn fast_forward_badge_is_centered_in_corner() {
        for label in settings::ALL[settings::Id::Fast as usize].values {
            let (rgba, w, h) = hud_chrome(None, Some(label), None, false, WIDTH, 3.).unwrap();
            let (w, h) = (w as usize, h as usize);
            let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
            for y in 0..h {
                for x in 0..w {
                    let a = rgba[(y * w + x) * 4 + 3];
                    if a > 32 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            assert!(
                x0 > w * 3 / 4 && y0 > h * 7 / 8,
                "{label} not in bottom-right"
            );
            // Measure inner icon + text ink inside the 2px rim.
            let (mut ix0, mut iy0, mut ix1, mut iy1) = (w, h, 0usize, 0usize);
            for y in (y0 + 3)..=(y1 - 3) {
                for x in (x0 + 3)..=(x1 - 3) {
                    let p = &rgba[(y * w + x) * 4..(y * w + x) * 4 + 3];
                    if p[0] > 90 || p[1] > 90 || p[2] > 90 {
                        ix0 = ix0.min(x);
                        iy0 = iy0.min(y);
                        ix1 = ix1.max(x);
                        iy1 = iy1.max(y);
                    }
                }
            }
            let (ml, mr) = (ix0 - x0, x1 - ix1);
            let (mt, mb) = (iy0 - y0, y1 - iy1);
            assert!(
                ml.abs_diff(mr) <= 2,
                "{label} horizontal padding off-center: left={ml} right={mr}"
            );
            assert!(
                mt.abs_diff(mb) <= 2,
                "{label} vertical padding off-center: top={mt} bottom={mb}"
            );
        }
    }

    #[test]
    #[ignore = "writes menu preview"]
    fn menu_preview() {
        let out = std::path::Path::new("work/runs/diag_menu_preview");
        std::fs::create_dir_all(out).unwrap();
        let (hud_rgba, hw, hh) =
            hud_chrome(Some(14), Some("1.5x"), None, false, WIDTH, 3.).unwrap();
        let mut hud_rgb = Vec::with_capacity((hw * hh * 3) as usize);
        for px in hud_rgba.as_chunks::<4>().0 {
            let a = px[3] as u32;
            hud_rgb.push(((px[0] as u32 * a + 32 * (255 - a)) / 255) as u8);
            hud_rgb.push(((px[1] as u32 * a + 10 * (255 - a)) / 255) as u8);
            hud_rgb.push(((px[2] as u32 * a + 16 * (255 - a)) / 255) as u8);
        }
        crate::capture::save_png_rgb24(&out.join("hud.png"), hud_rgb, hw, hh).unwrap();
        std::fs::write(out.join("hud.rgba"), &hud_rgba).unwrap();
        for (page, name) in [(4, "controls"), (5, "debug")] {
            let mut m = Menu::new(Pad::empty());
            m.set_context(MenuContext {
                recording_secs: Some(14),
                demo_available: true,
                in_demo: true,
            });
            m.turn_page(page);
            let (rgba, w, h) = m.draw(WIDTH, 3., false);
            let mut rgb = Vec::with_capacity((w * h * 3) as usize);
            for px in rgba.as_chunks::<4>().0 {
                let a = px[3] as u32;
                // Composite over a mid-tone backdrop so card bounds and alpha show clearly.
                rgb.push(((px[0] as u32 * a + 48 * (255 - a)) / 255) as u8);
                rgb.push(((px[1] as u32 * a + 36 * (255 - a)) / 255) as u8);
                rgb.push(((px[2] as u32 * a + 42 * (255 - a)) / 255) as u8);
            }
            crate::capture::save_png_rgb24(&out.join(format!("{name}.png")), rgb, w, h).unwrap();
        }
    }
}
