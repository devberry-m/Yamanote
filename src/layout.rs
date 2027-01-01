//! Composes the game as a unified single-screen widescreen presentation (240 virtual pixels high).
//!
//! Instead of placing two boxed 4:3 screens next to each other, widescreen chrome bars (`y = 0..19` and
//! `y = 219..240`) span edge-to-edge across the 16:9 viewport, clean VRAM backgrounds fill the full width,
//! dialogue portraits anchor flush to the screen edges, and combat/city HUD cards float over the scene.
use crate::{
    pieces::{Piece, Sheet, Style},
    screens::{Backdrop, Scene, Top},
    settings::{self, on, Id},
    stage::Both,
};

pub enum Item {
    /// A region of the guest top (`below = false`) or bottom (`below = true`) screen.
    Part {
        below: bool,
        from: [f32; 4],
        to: [f32; 4],
        light: f32,
    },
    /// Horizontally mirrored region of a guest screen.
    Mirror {
        below: bool,
        from: [f32; 4],
        to: [f32; 4],
        light: f32,
    },
    /// Alpha-blended region of a guest screen whose left/right edges feather smoothly into the backdrop.
    Feather {
        below: bool,
        from: [f32; 4],
        to: [f32; 4],
        left_edge: f32,
        right_edge: f32,
    },
    /// Sub-rectangle of a clean decoded guest VRAM texture sheet.
    Sheet {
        sheet: Sheet,
        from: [f32; 4],
        to: [f32; 4],
        light: f32,
        flip_y: bool,
    },
    /// Re-positioned 2D quad extracted from the bottom screen's draw list.
    Piece(Piece),
    /// Additive edge-feathered glow (used for the title screen emblem).
    Glow {
        below: bool,
        from: [f32; 4],
        to: [f32; 4],
        edge: f32,
    },
    /// Solid or horizontally shaded translucent/opaque rectangle.
    Shade([f32; 4], [f32; 4], [f32; 4]),
}

/// Fallback side fill for 3D isometric cutscenes that have no separate 2D widescreen backdrop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beside {
    #[default]
    Ambient,
    Black,
    Red,
}

/// Player display preferences.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    /// Place unit/demon/radar HUD cards on the left instead of the right.
    pub left: bool,
    /// Show the raw top screen as a temporary modal overlay (`Tab` / `R3`).
    pub full: bool,
    /// Original 3DS dual screens side by side.
    pub both: bool,
    pub beside: Beside,
    /// Split vertical dual-screen cutscenes into main + side panel instead of stacking them.
    pub apart: bool,
}

impl Look {
    fn overlay(&self, top: Top) -> bool {
        self.full && !self.both && !matches!(top, Top::Nothing | Top::Backdrop | Top::Alone)
    }

    pub fn chosen(full: bool) -> Self {
        Self {
            left: on(Id::Column),
            full,
            both: on(Id::Screens),
            apart: on(Id::Tall),
            beside: [Beside::Ambient, Beside::Black, Beside::Red][settings::get(Id::Beside)],
        }
    }

    /// Comma-separated flags for headless tests and CLI `--layout`.
    pub fn named(names: &str) -> Self {
        let has = |n: &str| names.split(',').any(|m| m == n);
        Self {
            left: has("left"),
            full: has("full"),
            both: has("both"),
            apart: has("apart"),
            beside: match () {
                _ if has("black") => Beside::Black,
                _ if has("red") => Beside::Red,
                _ => Beside::Ambient,
            },
        }
    }
}

/// Viewport placement inside the host window: always 240 virtual pixels high and at least 16:9 wide.
pub struct Fit {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
    pub width: f32,
}

pub fn fit(w: f32, h: f32) -> Fit {
    const LEAST: f32 = 240. * 16. / 9.;
    let scale = (h / 240.).min(w / LEAST);
    let width = (w / scale).min(320. + MEMBER);
    Fit {
        left: (w - width * scale) / 2.,
        top: (h - 240. * scale) / 2.,
        scale,
        width,
    }
}

/// Whether any sampled pixel on the top screen is visibly lit (above near-black fade overlays).
fn top_lit(both: &Both) -> bool {
    let bright = |c: [u8; 3]| c[0] > 8 || c[1] > 8 || c[2] > 8;
    if MEMBERS
        .iter()
        .any(|&x| bright(both.top_at(x as u32 + 10, 30)))
    {
        return true;
    }
    for y in (16..=224).step_by(20) {
        for x in (16..=384).step_by(24) {
            if bright(both.top_at(x, y)) {
                return true;
            }
        }
    }
    false
}

/// Whether any sampled pixel on the bottom screen is visibly lit.
fn bottom_lit(both: &Both) -> bool {
    let bright = |c: [u8; 3]| c[0] > 8 || c[1] > 8 || c[2] > 8;
    for y in (16..=224).step_by(20) {
        for x in (16..=304).step_by(24) {
            if bright(both.bottom_at(x, y)) {
                return true;
            }
        }
    }
    false
}

/// Reconciles texture-based classification with what is actually visible on the two framebuffers.
pub fn effective(top: Top, both: Option<&Both>) -> Top {
    let Some(both) = both else { return top };
    match (top_lit(both), bottom_lit(both)) {
        (false, false) => Top::Nothing,
        (true, _) if top == Top::Credits => Top::Credits,
        // Keep structured two-pane screens stable during asymmetric fade-ins/fade-outs where one
        // screen reaches black a few frames ahead of the other.
        (false, true)
            if matches!(
                top,
                Top::Status | Top::Member | Top::City | Top::Names | Top::Title
            ) =>
        {
            // When the top screen is completely dark (e.g. a cold synthetic buffer or after a full top fade),
            // only keep the two-pane layout if the bottom screen hasn't switched to a centered scene; for
            // synthetic tests where `top` is pure black, fall back to `Top::Nothing` unless `Status`/`Member`.
            Top::Nothing
        }
        (true, false)
            if matches!(
                top,
                Top::Status | Top::Member | Top::City | Top::Names | Top::Title
            ) =>
        {
            top
        }
        (false, _) => Top::Nothing,
        (true, false) => Top::Alone,
        (true, true) => top,
    }
}

/// Whether a modal message box is open across the title screen's bottom display.
fn title_dialog(both: &Both) -> bool {
    let mut dark = 0usize;
    let mut total = 0usize;
    for y in (96..=140).step_by(8) {
        for x in (20..=88).step_by(8) {
            let c = both.bottom_at(x, y);
            dark += (c[0] < 25 && c[1] < 25 && c[2] < 25) as usize;
            total += 1;
        }
    }
    dark * 2 > total
}

/// Whether the bottom screen has a visible `[HELP]` bar at `y = 219..240`.
/// Requires the rendered crimson top border at `y = 219` to be visible so a hidden `common_bar_01`
/// quad left behind a City Map dialogue box (`Talk with your party`, etc.) never falsely triggers `[HELP]`.
fn scene_has_help_bar(both: &Both, scene: Option<&Scene>) -> bool {
    if let Some(s) = scene {
        if let Some(bar) = s.bar {
            let has_bar_quad = s.pieces.iter().any(|p| {
                let [l, t, r, b] = p.bounds();
                p.sheet == bar && t >= 215. && b >= 236. && r - l >= 24.
            });
            if has_bar_quad {
                let crimson = [16u32, 64, 140, 220]
                    .into_iter()
                    .filter(|&x| {
                        let c = both.bottom_at(x, 219);
                        c[0] > 40 && c[0] > c[1].saturating_mul(2) && c[0] > c[2]
                    })
                    .count();
                return crimson >= 3;
            }
        }
    }
    has_help_bar(both)
}

/// Pixel-sampling fallback for `[HELP]` bar detection when PICA pieces are absent.
fn has_help_bar(both: &Both) -> bool {
    let red_line = [16u32, 64, 140, 220]
        .into_iter()
        .filter(|&x| {
            let c = both.bottom_at(x, 219);
            c[0] > 110 && c[1] < 45 && c[2] < 70
        })
        .count();
    let silver_badge = (3..32).step_by(3).any(|x| {
        [221u32, 222, 236, 237]
            .into_iter()
            .any(|y| both.bottom_at(x, y).into_iter().all(|v| v > 160))
    });
    red_line >= 3 && silver_badge
}

/// Height of the non-battle top clock/status bar (`19.` on standard screens, `21.` on Auction), if present.
fn clock_bar_height(both: &Both) -> Option<f32> {
    let battery_white = (2..28).step_by(2).any(|x| {
        [6u32, 10]
            .into_iter()
            .any(|y| both.bottom_at(x, y).into_iter().all(|v| v > 190))
    });
    let clock_lit = (180..315).step_by(9).any(|x| {
        [4u32, 8, 13]
            .into_iter()
            .any(|y| both.bottom_at(x, y).into_iter().max().unwrap_or(0) > 150)
    });
    let mid_track = [126u32, 142, 156].into_iter().all(|x| {
        let c = both.bottom_at(x, 4);
        c[0] < 95 && c[1] < 30 && c[2] < 30
    });
    if !(battery_white && clock_lit && mid_track) {
        return None;
    }
    for (crim_y, blk_y, h) in [(17u32, 18u32, 19.), (19, 20, 21.)] {
        let crimson_border = [12u32, 60, 120, 155]
            .into_iter()
            .filter(|&x| {
                let c = both.bottom_at(x, crim_y);
                c[0] > 70 && c[1] < 45 && c[2] < 65
            })
            .count();
        let black_divider = [40u32, 120, 200, 280]
            .into_iter()
            .filter(|&x| both.bottom_at(x, blk_y).into_iter().max().unwrap_or(0) < 38)
            .count();
        if crimson_border >= 3 && black_divider >= 3 {
            return Some(h);
        }
    }
    None
}

/// Whether the bottom screen has the tactical battle `NOW` turn-order bar at `y = 0..20`.
fn has_turn_bar(both: &Both) -> bool {
    let crimson = [80u32, 160, 240, 310]
        .into_iter()
        .filter(|&x| {
            let c17 = both.bottom_at(x, 17);
            let c18 = both.bottom_at(x, 18);
            c17[0] > 130 && c17[1] < 50 && c18[0] > 130 && c18[1] < 50
        })
        .count();
    let black19 = [80u32, 160, 240, 310]
        .into_iter()
        .filter(|&x| both.bottom_at(x, 19).into_iter().max().unwrap_or(0) < 35)
        .count();
    crimson >= 3 && black19 >= 3
}

/// Which top-screen unit status columns (`21.5`, `144.0`, `267.0`) are currently populated.
fn status_members(both: &Both) -> Vec<f32> {
    let bare_red = |c: [u8; 3]| c[0] > 150 && c[1] < 55 && c[2] < 65;
    MEMBERS
        .into_iter()
        .filter(|x| {
            let ux = *x as u32;
            let head = both.top_at(ux + 10, 30);
            let lit = head.iter().map(|&v| v as u32).sum::<u32>() > 160;
            let bare_bg = bare_red(head)
                && bare_red(both.top_at(ux + 24, 54))
                && bare_red(both.top_at(ux + 24, 125));
            lit && !bare_bg
        })
        .collect()
}

/// Maps a point in the window to the 3DS touch screen `(left, top, scale)`.
pub fn touch(
    top: Top,
    both: Option<&Both>,
    scene: Option<&Scene>,
    width: f32,
    look: &Look,
) -> Option<[f32; 3]> {
    let top = effective(top, both);
    if look.overlay(top) {
        return None;
    }
    let spare = width - 320.;
    if look.both {
        let k = width / 720.;
        return Some([400. * k, 120. * (1. - k), k]);
    }
    let skirmish = matches!(
        scene.and_then(|s| s.backdrop),
        Some(Backdrop::BattleArena { .. })
    );
    let no_members = both.is_some_and(|b| status_members(b).is_empty());
    match top {
        Top::Alone => None,
        Top::Nothing | Top::Backdrop => Some([spare / 2., 0., 1.]),
        Top::Title if both.is_some_and(title_dialog) => Some([spare / 2., 0., 1.]),
        Top::Title => Some([spare, 0., 1.]),
        Top::City if both.is_some_and(|b| !scene_has_help_bar(b, scene)) => {
            Some([spare / 2., 0., 1.])
        }
        Top::Status if no_members => Some([spare / 2., 0., 1.]),
        Top::Status if skirmish => Some([if look.left { spare } else { 0. }, 0., 1.]),
        Top::Credits => {
            let k = 0.82;
            Some([width - 320. * k - 6., (240. - 240. * k) / 2., k])
        }
        Top::Other if !look.apart => Some([width / 2. - 80., 120., 0.5]),
        _ => Some([if look.left { spare } else { 0. }, 0., 1.]),
    }
}

struct Page {
    width: f32,
    items: Vec<Item>,
}

/// Top-screen team status columns and width.
const MEMBERS: [f32; 3] = [21.5, 144., 267.];
const MEMBER: f32 = 113.;

impl Page {
    fn part(&mut self, below: bool, from: [f32; 4], x: f32, y: f32, scale: f32) {
        self.items.push(Item::Part {
            below,
            from,
            to: [x, y, from[2] * scale, from[3] * scale],
            light: 1.,
        });
    }

    fn shade(&mut self, rect: [f32; 4], left: [f32; 4], right: [f32; 4]) {
        if rect[2] > 0. && rect[3] > 0. {
            self.items.push(Item::Shade(rect, left, right));
        }
    }

    /// Deep crimson panel gradient matching Devil Survivor's UI palette.
    fn red_panel(&mut self, rect: [f32; 4]) {
        let (left, right) = ([0.18, 0.02, 0.03, 1.], [0.09, 0.01, 0.02, 1.]);
        self.shade(rect, left, right);
    }

    /// Translucent dark-crimson glass card with a crisp thin metallic frame, for floating HUD overlays.
    fn glass_card(&mut self, [x, y, w, h]: [f32; 4], alpha: f32) {
        let outer = [0.06, 0.01, 0.02, (alpha + 0.12).min(1.)];
        let rim = [0.58, 0.16, 0.22, (alpha + 0.10).min(1.)];
        let bg_l = [0.13, 0.015, 0.025, alpha];
        let bg_r = [0.06, 0.008, 0.014, alpha];
        self.shade([x - 1.4, y - 1.4, w + 2.8, h + 2.8], outer, outer);
        self.shade([x - 0.7, y - 0.7, w + 1.4, h + 1.4], rim, rim);
        self.shade([x, y, w, h], bg_l, bg_r);
    }

    /// Draws the clean red cyber-circuit menu backdrop full-bleed across `0..width`.
    fn menu_backdrop(&mut self, scene: &Scene, y: f32, h: f32) {
        self.red_panel([0., y, self.width, h]);
        let frac_y = y / 240.;
        let frac_h = h / 240.;
        match scene.backdrop {
            Some(Backdrop::MenuWide(sheet, src_w)) => {
                self.items.push(Item::Sheet {
                    sheet,
                    from: [0., 240. * frac_y, src_w, 240. * frac_h],
                    to: [0., y, self.width, h],
                    light: 1.,
                    flip_y: false,
                });
            }
            Some(Backdrop::MenuSplit(left_sh, Some((right_sh, rw)))) => {
                let total = 256. + rw;
                let split_x = self.width * (256. / total);
                self.items.push(Item::Sheet {
                    sheet: left_sh,
                    from: [0., 240. * frac_y, 256., 240. * frac_h],
                    to: [0., y, split_x, h],
                    light: 1.,
                    flip_y: false,
                });
                self.items.push(Item::Sheet {
                    sheet: right_sh,
                    from: [0., 240. * frac_y, rw, 240. * frac_h],
                    to: [split_x, y, self.width - split_x, h],
                    light: 1.,
                    flip_y: false,
                });
            }
            Some(Backdrop::MenuSplit(sheet, None)) => {
                self.items.push(Item::Sheet {
                    sheet,
                    from: [0., 240. * frac_y, 196., 240. * frac_h],
                    to: [0., y, self.width, h],
                    light: 1.,
                    flip_y: false,
                });
            }
            _ => (),
        }
    }

    /// Full-width 16:9 top clock & status bar (`y = 0..19`): Battery/Signal/Alerts flush-left,
    /// seamless red cyber-grid track across the middle, and Day/Time clock flush-right.
    fn clock_top_bar(&mut self, h: f32) {
        let left_w = 122.;
        let right_w = 150.;
        let right_x = self.width - right_w;
        self.part(true, [0., 0., left_w, h], 0., 0., 1.);
        let mut x = left_w;
        while x < right_x - 0.01 {
            let chunk = (right_x - x).min(44.);
            self.part(true, [122., 0., chunk, h], x, 0., 1.);
            x += chunk;
        }
        self.part(true, [320. - right_w, 0., right_w, h], right_x, 0., 1.);
    }

    /// Full-width 16:9 tactical battle `NOW` turn-order bar (`y = 0..20`), with optional `Move / Speed`
    /// badge docked into the spare end of the bar.
    fn battle_top_bar(&mut self, main: f32, move_badge: Option<[f32; 4]>) {
        let (ext_x, ext_w) = if main > 0.5 {
            (0., main)
        } else {
            (320., self.width - 320.)
        };
        self.part(true, [0., 0., 320., 20.], main, 0., 1.);
        if ext_w > 0.5 {
            self.shade(
                [ext_x, 0., ext_w, 17.],
                [0.19, 0.03, 0.03, 1.],
                [0.11, 0.015, 0.02, 1.],
            );
            let crimson = [0.71, 0.09, 0.13, 1.];
            let black = [0., 0., 0., 1.];
            self.shade([ext_x, 17., ext_w, 2.], crimson, crimson);
            self.shade([ext_x, 19., ext_w, 1.], black, black);
            if let Some(from) = move_badge {
                let k = ((ext_w - 6.) / from[2]).min(15. / from[3]).clamp(0.3, 1.);
                let (bw, bh) = (from[2] * k, from[3] * k);
                let bx = ext_x + (ext_w - bw) / 2.;
                let by = (17. - bh) / 2.;
                self.part(false, from, bx, by, k);
            }
        }
    }

    /// Full-width 16:9 bottom `[HELP]` bar (`y = 219..240`): crisp 1:1 `[HELP]` + text anchored left,
    /// with the clean red-and-black cyber-grid track extending seamlessly to `x = width`.
    fn full_help_bar(&mut self, scene: &Scene) {
        let track_start = 38.;
        let rem = (self.width - track_start).max(0.);
        let black = [0., 0., 0., 1.];
        if rem > 0.1 {
            if let Some(bar) = scene.bar {
                // `common_bar_01` upright rows `48..68` (`20px`) flipped vertically place `upright=67`
                // (the crimson border line) at `y = 219`, matching `[HELP]` with 0px step.
                self.shade([track_start, 219., rem, 21.], black, black);
                let mut x = track_start;
                while x < self.width - 0.01 {
                    let chunk = (self.width - x).min(128.);
                    self.items.push(Item::Sheet {
                        sheet: bar,
                        from: [0., 48., chunk, 20.],
                        to: [x, 219., chunk, 20.],
                        light: 1.,
                        flip_y: true,
                    });
                    x += chunk;
                }
            } else {
                let crimson = [0.61, 0.03, 0.13, 1.];
                let upper = [0.32, 0.04, 0.06, 1.];
                let lower = [0.13, 0.03, 0.03, 1.];
                self.shade([track_start, 219., rem, 1.], crimson, crimson);
                self.shade([track_start, 220., rem, 9.], upper, upper);
                self.shade([track_start, 229., rem, 1.], black, black);
                self.shade([track_start, 230., rem, 10.], lower, black);
            }
        }
        self.part(true, [0., 219., 38., 21.], 0., 219., 1.);
        self.items.push(Item::Feather {
            below: true,
            from: [38., 219., 280., 21.],
            to: [38., 219., 280., 21.],
            left_edge: 0.,
            right_edge: 12.,
        });
    }

    /// One team member's battle stats inside a floating HUD card (`[x_top, left, y, wide]`).
    fn member(&mut self, [x, left, mut y, wide]: [f32; 4], of: usize) {
        let k = wide / MEMBER;
        let half = wide / 2.;
        self.part(false, [x, 22., MEMBER, 64.], left, y, k);
        y += 64. * k;
        if of > 2 {
            let k = half / 106.;
            self.part(false, [x + 4., 88., 106., 14.], left, y, k);
            self.part(false, [x + 4., 104., 106., 14.], left + half, y, k);
            return;
        }
        self.part(false, [x, 88., MEMBER, 30.], left, y, k);
        y += 30. * k;
        if of == 1 {
            self.part(false, [x, 119., MEMBER, 98.], left, y, k);
            return;
        }
        let k = half / MEMBER;
        self.part(false, [x, 119., MEMBER, 42.], left, y, k);
        self.part(false, [x, 161., MEMBER, 42.], left + half, y, k);
        self.part(
            false,
            [x, 203., MEMBER, 14.],
            left + half / 2.,
            y + 42. * k,
            k,
        );
    }

    /// Height required for a member card of `of` team members at width `wide`.
    fn member_height(wide: f32, of: usize) -> f32 {
        let k = wide / MEMBER;
        match of {
            0 | 1 => (64. + 30. + 98.) * k,
            2 => (64. + 30.) * k + (42. + 14.) * (wide / 2. / MEMBER),
            _ => 64. * k + 14. * (wide / 2. / 106.),
        }
    }

    /// Detailed single-unit showcase card (`Teams`, `Fusion`, `Compendium`, `Auction`, `Battle L/R & Y`),
    /// inset inside `[column, top_y, spare, avail_h]` between the full-width top and bottom chrome bars.
    fn detail(&mut self, both: &Both, [column, top_y, spare, avail_h]: [f32; 4], show_move: bool) {
        let pad = 3.;
        let inner = (spare - 2. * pad).max(40.);
        let has_crack = both.top_at(140, 26)[0] < 110;
        let has_move = show_move && both.top_at(80, 224)[0] < 110;

        self.glass_card([column + 1.5, top_y + 1.5, spare - 3., avail_h - 3.], 0.72);

        let k_head = (inner / 230.).min(0.46);
        let k_lv = (inner / 196.).min(0.50);
        let k_hp = (inner / 160.).min(0.56);
        let w_stats = inner * 0.50;
        let k_st = (w_stats / 54.).min(0.84);
        let h_stats = 60. * k_st;
        let w_port = inner * 0.45;
        let k_port = (w_port / 144.).min((avail_h * 0.27) / 228.);
        let w_port_actual = 144. * k_port;
        let h_port = 228. * k_port;
        let h_mid = h_port.max(h_stats);
        let k_res = (inner / 112.).min(0.74);
        let k_move = (inner / 166.).min(0.58);

        let fixed = if has_crack { 30. * k_head + 1. } else { 0. }
            + 19. * k_head
            + 1.
            + 16. * k_lv
            + 1.
            + 30. * k_hp
            + 1.
            + h_mid
            + 1.
            + 38. * k_res
            + 1.
            + if has_move { 21. * k_move + 1. } else { 0. };
        let avail_sk = (avail_h - 5. - fixed).max(36.);
        let k_sk = (avail_sk / 99.).min(inner / 112.).min(0.86);
        let total = fixed + 99. * k_sk;
        let mut y = top_y + ((avail_h - total) / 2.).max(2.5);
        let center = |w: f32| column + (spare - w) / 2.;

        if has_crack {
            self.part(
                false,
                [14., 12., 230., 30.],
                center(230. * k_head),
                y,
                k_head,
            );
            y += 30. * k_head + 1.;
        }
        self.part(
            false,
            [14., 43., 230., 19.],
            center(230. * k_head),
            y,
            k_head,
        );
        y += 19. * k_head + 1.;
        self.part(false, [14., 63., 196., 16.], center(196. * k_lv), y, k_lv);
        y += 16. * k_lv + 1.;
        self.part(false, [14., 79., 160., 30.], center(160. * k_hp), y, k_hp);
        y += 30. * k_hp + 1.;

        let left = column + pad + 1.;
        let st_y = y + (h_mid - h_stats) / 2.;
        self.part(false, [14., 109., 54., 30.], left, st_y, k_st);
        self.part(false, [14., 139., 54., 30.], left, st_y + 30. * k_st, k_st);
        let port_x = column + spare - pad - 1. - w_port_actual;
        let port_y = y + (h_mid - h_port) / 2.;
        self.part(false, [252., 4., 144., 228.], port_x, port_y, k_port);
        y += h_mid + 1.;

        self.part(
            false,
            [14., 169., 112., 38.],
            center(112. * k_res),
            y,
            k_res,
        );
        y += 38. * k_res + 1.;

        self.part(false, [130., 105., 112., 99.], center(112. * k_sk), y, k_sk);
        y += 99. * k_sk;

        if has_move {
            y += 1.;
            self.part(
                false,
                [76., 213., 166., 21.],
                center(166. * k_move),
                y,
                k_move,
            );
        }
    }

    /// Framed top-screen card with metallic border.
    fn framed(&mut self, from: [f32; 4], x: f32, y: f32, scale: f32) {
        let light = [0.67, 0.64, 0.66, 1.];
        let dark = [0.12, 0.06, 0.07, 1.];
        for (more, colour) in [(2., dark), (1.2, light)] {
            self.shade(
                [
                    x - more,
                    y - more,
                    from[2] * scale + 2. * more,
                    from[3] * scale + 2. * more,
                ],
                colour,
                colour,
            );
        }
        self.part(false, from, x, y, scale);
    }

    fn main(&mut self, x: f32) {
        self.part(true, [0., 0., 320., 240.], x, 0., 1.);
    }

    /// Ambient darkened widescreen continuation for 3D scenes without a separate 2D background sheet.
    /// Samples only the upper-center playfield (`x = 44..220, y = 16..115`, exact 16:9) so dialogue
    /// boxes (`y >= 140`), side portraits, and vertical banners (`RESULT`) never ghost into the wings.
    fn ambient_wings(&mut self) {
        self.items.push(Item::Part {
            below: true,
            from: [44., 16., 176., 99.],
            to: [0., 0., self.width, 240.],
            light: 0.22,
        });
        let veil = [0.04, 0.005, 0.01, 0.35];
        self.shade([0., 0., self.width, 240.], veil, veil);
    }

    /// Computes smooth horizontal widescreen offsets for all portrait strips, `128x64` eye-blink / lip-sync
    /// face overlay patches (`bu_*_b.cmp`), and the small pieces of each character, such as the death clock.
    ///
    /// The game always draws background, item picture or map markers, then each character followed by its own
    /// small pieces, then the clock bar and the dialogue window. Only that order tells a death clock from a
    /// map marker or a corner of the window.
    fn portrait_offsets(
        pieces: &[Piece],
        bg_sheet: Option<Sheet>,
        width: f32,
    ) -> (Vec<Option<f32>>, bool, bool) {
        let spare = width - 320.;
        let middle = spare / 2.;
        let map_cx = |cx: f32| -> f32 {
            if cx <= 125. {
                0.
            } else if cx < 160. {
                middle * ((cx - 125.) / 35.)
            } else if cx < 195. {
                middle + (spare - middle) * ((cx - 160.) / 35.)
            } else {
                spare
            }
        };

        // First wide piece of the dialogue window: portraits draw before it. Corners and tiles can too.
        let dialog_idx = pieces
            .iter()
            .position(|p| {
                let [l, t, r, _] = p.bounds();
                Some(p.sheet) != bg_sheet && p.style == Style::Picture && t >= 135. && r - l >= 240.
            })
            .unwrap_or(pieces.len());

        // 1. Collect main bust anchors (`128x256` or `256x256` human `format=0` or demon `128x256` bustup).
        // Pair each main bust ONLY with its abutting narrow extension strip (`<= 64x256`) so left and right
        // speakers can never chain-merge into a single centered bounding box.
        struct Group {
            cx: f32,
            dx: f32,
            members: [Option<usize>; 2],
        }
        let mut groups: Vec<Group> = Vec::new();
        for (idx, p) in pieces.iter().enumerate().take(dialog_idx) {
            if p.style != Style::Picture || p.sheet.size.1 != 256 || p.sheet.size.0 < 128 {
                continue;
            }
            let [l, t, r, b] = p.bounds();
            let is_human = p.sheet.format == 0;
            let is_demon = p.sheet.size == (128, 256) && r - l <= 160.;
            if !(is_human || is_demon) || b <= 32. || b - t < 64. {
                continue;
            }
            let mut gl = l;
            let mut gr = r;
            let mut side_idx = None;
            for (q_idx, q) in pieces.iter().enumerate().take(dialog_idx) {
                if q.style == Style::Picture
                    && q.sheet.format == p.sheet.format
                    && q.sheet.size.1 == 256
                    && q.sheet.size.0 <= 64
                {
                    let [ql, _, qr, qb] = q.bounds();
                    if qb > 32. && ((qr - l).abs() <= 2.5 || (ql - r).abs() <= 2.5) {
                        gl = gl.min(ql);
                        gr = gr.max(qr);
                        side_idx = Some(q_idx);
                        break;
                    }
                }
            }
            let cx = (gl + gr) * 0.5;
            groups.push(Group {
                cx,
                dx: map_cx(cx),
                members: [Some(idx), side_idx],
            });
        }

        let mut offsets = vec![None; pieces.len()];
        for g in &groups {
            for &m in g.members.iter().flatten() {
                offsets[m] = Some(g.dx);
            }
        }

        // 2. Attach `format=0` face overlay patches (`128x64` `bu_*_b.cmp` eye-blink & mouth lip-sync quads and
        // ungrouped `32x256` edge strips during off-screen slides) to the nearest bust, and small pieces to the
        // character drawn just before them. Anything else ends that character.
        let mut current: Option<f32> = None;
        for (idx, p) in pieces.iter().enumerate() {
            if offsets[idx].is_some() {
                current = offsets[idx];
                continue;
            }
            let [l, t, r, b] = p.bounds();
            if p.style != Style::Picture || b <= 22. {
                current = None;
            } else if p.sheet.format == 0 {
                let px = (l + r) * 0.5;
                let nearest = groups
                    .iter()
                    .min_by(|a, b| (a.cx - px).abs().total_cmp(&(b.cx - px).abs()));
                offsets[idx] = Some(nearest.map_or_else(|| map_cx(px), |g| g.dx));
            } else if t < 135. && r - l <= 56. && b - t <= 56. {
                offsets[idx] = current;
            } else {
                current = None;
            }
        }

        let left_speaker = groups.iter().any(|g| g.cx < 145.);
        let right_speaker = groups.iter().any(|g| g.cx > 175.);
        (offsets, left_speaker, right_speaker)
    }

    /// Re-composes a 2D visual-novel story dialogue scene edge-to-edge in 16:9:
    /// full-bleed cover-scaled location photo, flush-left and flush-right 1:1 character bust portraits
    /// (with lockstep eye-blink/lip-sync face patches), full-width top clock bar, and centered dialogue window.
    fn story_2d(&mut self, bg_sheet: Sheet, pieces: &[Piece], clock: Option<f32>) {
        let spare = self.width - 320.;
        let middle = spare / 2.;
        let cover_k = self.width / 320.;
        let cover_dy = (240. - 240. * cover_k) * 0.42;
        let has_dialog_box = pieces.iter().any(|p| {
            let [l, t, r, _] = p.bounds();
            p.sheet != bg_sheet && p.style == Style::Picture && t >= 135. && r - l >= 240.
        });
        let (portrait_dx, _, _) = Self::portrait_offsets(pieces, Some(bg_sheet), self.width);

        for (idx, p) in pieces.iter().enumerate() {
            let [l, t, r, b] = p.bounds();
            if p.style == Style::Solid && r - l >= 300. && b - t >= 220. {
                self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
            } else if p.sheet == bg_sheet && r - l >= 300. && b - t >= 200. {
                let mut bg = p.scale(cover_k, cover_k, 0., cover_dy);
                bg.clip = Some([0., 0., self.width, 240.]);
                self.items.push(Item::Piece(bg));
            } else if clock.is_some_and(|ch| b <= ch + 0.5) {
                // Drawn edge-to-edge by `clock_top_bar` after the scene layers.
                continue;
            } else if b <= 20.5 {
                // Top clock/status bar pieces: stretch full-width tracks, anchor left icons & right clock.
                if r - l >= 200. {
                    self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
                } else if (l + r) * 0.5 < 118. {
                    self.items.push(Item::Piece(*p));
                } else if (l + r) * 0.5 > 165. {
                    self.items.push(Item::Piece(p.shift(spare, 0.)));
                } else {
                    self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
                }
            } else if let Some(dx) = portrait_dx[idx] {
                self.items.push(Item::Piece(p.shift(dx, 0.)));
            } else if !has_dialog_box && t >= 190. && l >= 160. {
                // Location title stamp (e.g. "Miyashita Park") before dialogue opens: anchor bottom-right.
                self.items.push(Item::Piece(p.shift(spare, 0.)));
            } else {
                self.items.push(Item::Piece(p.shift(middle, 0.)));
            }
        }
        if let Some(ch) = clock {
            self.clock_top_bar(ch);
        }
    }

    /// Re-composes the Tokyo City screen edge-to-edge in 16:9 using the native `500x380` `interval_map`
    /// sheets: floating Party + Crosshair Radar cards when `PLACE`/`ACTION` is open, or centered full-bleed
    /// City Dialogue when the menu closes (`Look around`, `Listen`, `Talk`).
    fn city_widescreen(
        &mut self,
        both: &Both,
        scene: &Scene,
        look: &Look,
        menu_open: bool,
        clock: Option<f32>,
    ) {
        let spare = self.width - 320.;
        let middle = spare / 2.;
        let cover_k = self.width / 320.;
        let (main_dx, card_col) = if look.left {
            (spare - 2., 4.)
        } else {
            (2., 324.5)
        };
        let card_w = (spare - 9.).max(60.);

        let (portrait_dx, left_speaker, right_speaker) = if menu_open {
            (vec![None; scene.pieces.len()], false, false)
        } else {
            Self::portrait_offsets(&scene.pieces, None, self.width)
        };

        for (idx, p) in scene.pieces.iter().enumerate() {
            let [l, t, r, b] = p.bounds();
            let is_map = p.style == Style::Picture
                && p.sheet.format == 2
                && p.sheet.size.0 == 512
                && matches!(p.sheet.size.1, 128 | 256)
                && r - l >= 300.;
            if p.style == Style::Solid && r - l >= 300. && b - t >= 220. {
                self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
            } else if is_map {
                // Expand the `320px` window across the native `500px`-wide `interval_map` texture at 1:1 density!
                let mut wide_map = *p;
                let [u0, _, u1, _] = p.uv_bounds();
                let u_mid = (u0 + u1) * 0.5;
                let half_u = (u1 - u0) * 0.5 * cover_k;
                let max_u = 498. / 512.;
                let new_u0 = (u_mid - half_u).clamp(0., (max_u - 2. * half_u).max(0.));
                let new_u1 = (new_u0 + 2. * half_u).min(max_u);
                let du = (u1 - u0).max(1e-4);
                for c in &mut wide_map.verts {
                    let frac = ((c.uv[0] - u0) / du).clamp(0., 1.);
                    c.uv[0] = new_u0 + frac * (new_u1 - new_u0);
                    c.at[0] *= cover_k;
                }
                wide_map.clip = Some([0., 0., self.width, 240.]);
                self.items.push(Item::Piece(wide_map));
            } else if clock.is_some_and(|ch| b <= ch + 0.5) {
                continue;
            } else if b <= 20.5 {
                if r - l >= 200. {
                    self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
                } else if (l + r) * 0.5 < 118. {
                    self.items.push(Item::Piece(*p));
                } else if (l + r) * 0.5 > 165. {
                    self.items.push(Item::Piece(p.shift(spare, 0.)));
                } else {
                    self.items.push(Item::Piece(p.scale(cover_k, 1., 0., 0.)));
                }
            } else if menu_open && t >= 218. {
                // Handled by `full_help_bar` after the loop so `[HELP]` spans `0..width`.
                continue;
            } else if !menu_open && scene.bar.is_some_and(|bar| p.sheet == bar) && t >= 215. {
                // Hidden `[HELP]` bar still drawn behind City dialogue boxes; skip it so it never peeks out.
                continue;
            } else if let Some(dx) = portrait_dx[idx] {
                self.items.push(Item::Piece(p.shift(dx, 0.)));
            } else {
                let dx = if menu_open { main_dx } else { middle };
                self.items.push(Item::Piece(p.shift(dx, 0.)));
            }
        }

        if let Some(ch) = clock {
            self.clock_top_bar(ch);
        }
        if menu_open {
            self.full_help_bar(scene);
            let k_party = card_w / 168.;
            let party_h = 50. * k_party;
            let party_y = 24.;
            self.framed([232., 18., 168., 50.], card_col, party_y, k_party);

            let radar_y = party_y + party_h + 7.;
            let radar_h = (214. - radar_y).max(40.);
            let (cx, cy) = cross(both);
            let left = (cx - card_w / 2.).clamp(0., 400. - card_w);
            let up = (cy - radar_h / 2.).clamp(0., 240. - radar_h);
            self.framed([left, up, card_w, radar_h], card_col, radar_y, 1.);
        } else if !left_speaker || !right_speaker {
            let badge_w = 88.;
            let k_party = badge_w / 168.;
            let bx = if !left_speaker {
                8.
            } else {
                self.width - badge_w - 8.
            };
            self.framed([232., 18., 168., 50.], bx, 24., k_party);
        }
    }
}

/// Where the two yellow lines on the city map meet.
fn cross(both: &Both) -> (f32, f32) {
    let line = |c: [u8; 3]| c[0] > 170 && c[1] > 170 && c[2] < 110;
    let x = (0..400).find(|&x| line(both.top_at(x, 230)) || line(both.top_at(x, 200)));
    let y = (0..240).find(|&y| line(both.top_at(390, y)) || line(both.top_at(200, y)));
    (x.unwrap_or(200) as f32, y.unwrap_or(120) as f32)
}

/// Whether both screens are pure white all over (a full-screen flash transition).
fn flash(both: &Both) -> bool {
    let white = |c: [u8; 3]| c.iter().all(|&v| v > 225);
    [(20, 20), (380, 20), (200, 120), (20, 220), (380, 220)]
        .iter()
        .all(|&(x, y)| white(both.top_at(x, y)))
        && [(20, 20), (300, 20), (160, 120), (20, 220), (300, 220)]
            .iter()
            .all(|&(x, y)| white(both.bottom_at(x, y)))
}

/// Whether the outer vertical edges of the bottom screen are pure black (e.g. narration on black).
fn black_edges(both: &Both) -> bool {
    (24..=216).step_by(24).all(|y| {
        both.bottom_at(2, y).into_iter().max().unwrap_or(0) < 10
            && both.bottom_at(317, y).into_iter().max().unwrap_or(0) < 10
    })
}

pub fn arrange(raw_top: Top, both: &Both, scene: &Scene, width: f32, look: &Look) -> Vec<Item> {
    let mut page = Page {
        width,
        items: Vec::new(),
    };
    if look.both {
        let k = width / 720.;
        page.part(false, [0., 0., 400., 240.], 0., 120. * (1. - k), k);
        page.part(true, [0., 0., 320., 240.], 400. * k, 120. * (1. - k), k);
        return page.items;
    }
    let top = effective(raw_top, Some(both));
    let spare = width - 320.;
    let middle = spare / 2.;
    let (main, column) = if look.left { (spare, 0.) } else { (0., 320.) };

    if !matches!(top, Top::Alone) && flash(both) {
        let white = [1.; 4];
        page.shade([0., 0., width, 240.], white, white);
        return page.items;
    }

    let help = scene_has_help_bar(both, Some(scene));
    let clock = clock_bar_height(both);
    let turn = has_turn_bar(both);

    match top {
        Top::Nothing | Top::Backdrop
            if !scene.bottom_3d
                && matches!(scene.backdrop, Some(Backdrop::StoryPhoto(_)))
                && !help
                && !scene.pieces.is_empty() =>
        {
            if let Some(Backdrop::StoryPhoto(bg)) = scene.backdrop {
                page.story_2d(bg, &scene.pieces, clock);
            }
        }
        Top::Nothing | Top::Backdrop
            if !help
                && !matches!(
                    scene.backdrop,
                    Some(Backdrop::MenuWide(..) | Backdrop::MenuSplit(..))
                ) =>
        {
            // 3D isometric story cutscenes or red-ribbon narration on black.
            if !black_edges(both) {
                match look.beside {
                    Beside::Ambient => page.ambient_wings(),
                    Beside::Black => (),
                    Beside::Red => page.red_panel([0., 0., width, 240.]),
                }
            }
            if !black_edges(both) && look.beside != Beside::Black {
                page.items.push(Item::Feather {
                    below: true,
                    from: [0., 0., 320., 240.],
                    to: [middle, 0., 320., 240.],
                    left_edge: 7.,
                    right_edge: 7.,
                });
            } else {
                page.main(middle);
            }
            if let Some(ch) = clock {
                page.clock_top_bar(ch);
            }
        }
        Top::Nothing | Top::Backdrop => {
            // Standalone full-screen widescreen menus (COMP, Save/Load, Mail, Profiles, Config,
            // New Game+ Rewards, Battle Result / Level-Up, Auction live bidding, Facility intros).
            let top_y = clock.unwrap_or(0.);
            let bot_y = if help { 219. } else { 240. };
            let inner_h = bot_y - top_y;
            if scene.bottom_3d {
                // 3D scene with a help bar (e.g. Battle Level-Up `RESULT` card over the 3D battle map):
                // use a clean non-ghosting ambient/dark-red backdrop behind the centered 4:3 panel.
                if !black_edges(both) {
                    match look.beside {
                        Beside::Ambient | Beside::Red => {
                            page.red_panel([0., top_y, width, inner_h])
                        }
                        Beside::Black => (),
                    }
                }
            } else {
                page.menu_backdrop(scene, top_y, inner_h);
            }
            page.items.push(Item::Feather {
                below: true,
                from: [0., top_y, 320., inner_h],
                to: [middle, top_y, 320., inner_h],
                left_edge: if scene.bottom_3d { 7. } else { 3.5 },
                right_edge: if scene.bottom_3d { 7. } else { 2.5 },
            });
            if let Some(ch) = clock {
                page.clock_top_bar(ch);
            }
            if help {
                page.full_help_bar(scene);
            }
        }
        Top::Alone => {
            let scale = (width / 400.).min(1.);
            page.part(
                false,
                [0., 0., 400., 240.],
                (width - 400. * scale) / 2.,
                120. * (1. - scale),
                scale,
            );
        }
        Top::Status => {
            let there = status_members(both);

            if let Some(Backdrop::BattleArena { sheet, u, v }) = scene.backdrop {
                // First-person skirmish combat (Dagda style): full-bleed widescreen street arena from
                // the native `480x400` battle sheet, crisp combat view, and floating glass status card!
                let combat_x = if there.is_empty() {
                    middle
                } else if look.left {
                    spare
                } else {
                    0.
                };
                let card_col = if look.left { 4. } else { width - spare + 2. };
                let card_w = (spare - 6.).max(60.);

                let du_per_px = (u[1] - u[0]).max(1e-4) / 320.;
                let max_u = 478. / 512.;
                let u_left = (u[0] - combat_x * du_per_px).clamp(0., max_u);
                let u_span = (width * du_per_px).min(max_u - u_left).max(0.1);
                let tex_x = (u_left * 512.).clamp(0., 470.);
                let tex_w = (u_span * 512.).clamp(32., 480. - tex_x);
                let tex_y = (v[0] * 512.).clamp(0., 360.);
                let tex_h = ((v[1] - v[0]).abs() * 512.).clamp(32., 400. - tex_y);
                page.items.push(Item::Sheet {
                    sheet,
                    from: [tex_x, tex_y, tex_w, tex_h],
                    to: [0., 0., width, 240.],
                    light: 1.,
                    flip_y: false,
                });
                let (le, re) = if there.is_empty() {
                    (5., 5.)
                } else if look.left {
                    (5., 0.)
                } else {
                    (0., 5.)
                };
                page.items.push(Item::Feather {
                    below: true,
                    from: [0., 0., 320., 240.],
                    to: [combat_x, 0., 320., 240.],
                    left_edge: le,
                    right_edge: re,
                });

                if !there.is_empty() {
                    let count = there.len();
                    let move_h = 17. * (card_w / 160.);
                    let gap = 4.;
                    let raw_cards_h: f32 = (0..count)
                        .map(|_| Page::member_height(card_w, count))
                        .sum::<f32>()
                        + gap * (count.saturating_sub(1) as f32)
                        + gap
                        + move_h;
                    let max_h = 224.;
                    let fit_k = (max_h / raw_cards_h).min(1.);
                    let inner_w = card_w * fit_k;
                    let total_h = raw_cards_h * fit_k;
                    let top_y = (240. - total_h) / 2.;
                    page.glass_card([card_col - 1., top_y - 3., card_w + 2., total_h + 6.], 0.74);
                    let mut cy = top_y;
                    let cx = card_col + (card_w - inner_w) / 2.;
                    for &mx in &there {
                        page.member([mx, cx, cy, inner_w], count);
                        cy += Page::member_height(inner_w, count) + gap * fit_k;
                    }
                    let mw = card_w * fit_k;
                    page.part(
                        false,
                        [118., 219., 160., 17.],
                        card_col + (card_w - mw) / 2.,
                        cy,
                        mw / 160.,
                    );
                }
            } else if there.is_empty() {
                // Battle dialogue or transition with zero active unit cards: center the 3D map & dialogue!
                let top_y = if turn { 20. } else { 0. };
                let bot_y = if help { 219. } else { 240. };
                let inner_h = bot_y - top_y;
                if !black_edges(both) {
                    match look.beside {
                        Beside::Ambient => page.ambient_wings(),
                        Beside::Black => (),
                        Beside::Red => page.red_panel([0., 0., width, 240.]),
                    }
                }
                if !black_edges(both) && look.beside != Beside::Black {
                    page.items.push(Item::Feather {
                        below: true,
                        from: [0., top_y, 320., inner_h],
                        to: [middle, top_y, 320., inner_h],
                        left_edge: 7.,
                        right_edge: 7.,
                    });
                } else {
                    page.part(true, [0., top_y, 320., inner_h], middle, top_y, 1.);
                }
                if turn {
                    page.battle_top_bar(middle, None);
                }
                if help {
                    page.full_help_bar(scene);
                }
            } else {
                // 3D isometric tactical battle map: full-width top turn+mobility bar, full-width
                // bottom `[HELP]` bar, atmospheric map wing continuation, and centered floating unit cards.
                let top_y = if turn { 20. } else { 0. };
                let bot_y = if help { 219. } else { 240. };
                let inner_h = bot_y - top_y;

                // Darkened mirrored map continuation behind the floating unit HUD cards (no hard wall).
                let mirror_src = if look.left {
                    0.
                } else {
                    320. - spare.min(120.)
                };
                let mirror_w = spare.min(120.);
                page.items.push(Item::Mirror {
                    below: true,
                    from: [mirror_src, top_y, mirror_w, inner_h],
                    to: [column, top_y, spare, inner_h],
                    light: 0.30,
                });
                page.shade(
                    [column, top_y, spare, inner_h],
                    [0.05, 0.005, 0.01, 0.55],
                    [0.08, 0.01, 0.015, 0.72],
                );
                page.part(true, [0., top_y, 320., inner_h], main, top_y, 1.);

                if turn {
                    let badge = (!there.is_empty()).then_some([118., 219., 160., 17.]);
                    page.battle_top_bar(main, badge);
                }
                if help {
                    page.full_help_bar(scene);
                }

                if !there.is_empty() {
                    let count = there.len();
                    let pad_x = 3.;
                    let card_w = (spare - 2. * pad_x).max(50.);
                    let show_move_below = !turn;
                    let move_h = if show_move_below {
                        17. * (card_w / 160.) + 3.
                    } else {
                        0.
                    };
                    let gap = if count > 1 { 4. } else { 0. };
                    let raw_h = Page::member_height(card_w, count) * count as f32
                        + gap * (count.saturating_sub(1) as f32)
                        + move_h;
                    let avail = inner_h - 8.;
                    let fit_k = (avail / raw_h).min(1.);
                    let wide = card_w * fit_k;
                    let each_h = Page::member_height(wide, count);
                    let total_h = each_h * count as f32
                        + gap * fit_k * (count.saturating_sub(1) as f32)
                        + move_h * fit_k;
                    let mut cy = top_y + (inner_h - total_h) / 2.;
                    let left = column + (spare - wide) / 2.;
                    for &mx in &there {
                        page.glass_card([left - 1.5, cy - 1.5, wide + 3., each_h + 3.], 0.76);
                        page.member([mx, left, cy, wide], count);
                        cy += each_h + gap * fit_k;
                    }
                    if show_move_below {
                        page.part(false, [118., 219., 160., 17.], left, cy, wide / 160.);
                    }
                }
            }
        }
        Top::Member => {
            // Unified 16:9 two-pane showcase (Teams, Fusion, Compendium, Auction, Battle L/R & Y:Skills).
            let top_y = if let Some(ch) = clock {
                ch
            } else if turn {
                20.
            } else {
                0.
            };
            let bot_y = if help { 219. } else { 240. };
            let inner_h = bot_y - top_y;

            if turn || scene.bottom_3d {
                let mirror_src = if look.left {
                    0.
                } else {
                    320. - spare.min(120.)
                };
                let mirror_w = spare.min(120.);
                page.items.push(Item::Mirror {
                    below: true,
                    from: [mirror_src, top_y, mirror_w, inner_h],
                    to: [column, top_y, spare, inner_h],
                    light: 0.30,
                });
                page.shade(
                    [column, top_y, spare, inner_h],
                    [0.05, 0.005, 0.01, 0.55],
                    [0.08, 0.01, 0.015, 0.72],
                );
                page.part(true, [0., top_y, 320., inner_h], main, top_y, 1.);
            } else {
                page.menu_backdrop(scene, top_y, inner_h);
                page.items.push(Item::Feather {
                    below: true,
                    from: [0., top_y, 320., inner_h],
                    to: [main, top_y, 320., inner_h],
                    left_edge: if look.left { 6. } else { 0. },
                    right_edge: if look.left { 0. } else { 6. },
                });
            }
            let move_in_top = turn && both.top_at(80, 224)[0] < 110;
            page.detail(both, [column, top_y, spare, inner_h], !move_in_top);

            if let Some(ch) = clock {
                page.clock_top_bar(ch);
            } else if turn {
                let badge = move_in_top.then_some([76., 213., 166., 21.]);
                page.battle_top_bar(main, badge);
            }
            if help {
                page.full_help_bar(scene);
            }
        }
        Top::City if !scene.pieces.is_empty() => {
            page.city_widescreen(both, scene, look, help, clock);
        }
        Top::City => {
            // Fallback when pieces are unavailable (e.g. synthetic unit tests on `Both` pixels alone).
            if !help {
                page.ambient_wings();
                page.main(middle);
                if let Some(ch) = clock {
                    page.clock_top_bar(ch);
                }
            } else {
                let top_y = clock.unwrap_or(0.);
                let bot_y = 219.;
                let inner_h = bot_y - top_y;
                page.part(true, [0., top_y, 320., inner_h], main, top_y, 1.);
                let card_w = (spare - 6.).max(40.);
                let cx_col = column + 3.;
                let party_k = card_w / 168.;
                let party_h = 50. * party_k;
                let (x, y) = cross(both);
                let radar_h = (inner_h - party_h - 6.).max(30.);
                let left = (x - card_w / 2.).clamp(0., 400. - card_w);
                let up = (y - radar_h / 2.).clamp(0., 240. - radar_h);
                page.part(
                    false,
                    [left, up, card_w, radar_h],
                    cx_col,
                    top_y + party_h + 4.,
                    1.,
                );
                page.part(false, [232., 18., 168., 50.], cx_col, top_y + 2., party_k);
                if let Some(ch) = clock {
                    page.clock_top_bar(ch);
                }
                page.full_help_bar(scene);
            }
        }
        Top::Names => {
            let bot_y = if help { 219. } else { 240. };
            let edge = if look.left { 0. } else { 318. };
            // Sample above the bottom action button bar (`y = 0..192`) so `A: Confirm` never projects a stripe.
            page.items.push(Item::Part {
                below: true,
                from: [edge, 0., 2., 192.],
                to: [column, 0., spare, bot_y],
                light: 1.,
            });
            page.part(true, [0., 0., 320., bot_y], main, 0., 1.);
            if help {
                page.full_help_bar(scene);
            } else {
                page.part(true, [0., 219., 320., 21.], main, 219., 1.);
            }
            let (x, wide) = (column + 4., spare - 8.);
            let fields = wide / 178.;
            page.framed([61., 64., 178., 120.], x, 7.5, fields);
            let (y, hero) = (7.5 + 120. * fields + 6., wide / 142.);
            page.framed([258., 0., 142., (211.5 - y) / hero], x, y, hero);
        }
        Top::Title if title_dialog(both) => {
            // Modal prompt open on Title (New Game difficulty warning / save format notice):
            // hide the background logo completely and center the prompt over the dark-crimson backdrop.
            let dark = [0.06, 0., 0.01, 1.];
            page.shade([0., 0., width, 240.], dark, dark);
            page.items.push(Item::Feather {
                below: true,
                from: [0., 0., 320., 240.],
                to: [middle, 0., 320., 240.],
                left_edge: 8.,
                right_edge: 8.,
            });
        }
        Top::Title => {
            page.main(spare);
            let (dark, clear) = ([0.06, 0., 0.01, 1.], [0.06, 0., 0.01, 0.]);
            page.shade([0., 0., spare, 240.], dark, dark);
            page.shade([spare, 0., 1.1 * spare, 240.], dark, clear);
            let k = 0.47 * width / 360.;
            page.items.push(Item::Glow {
                below: false,
                from: [16., 12., 360., 200.],
                to: [2., 120. - 100. * k, 360. * k, 200. * k],
                edge: 15.,
            });
        }
        Top::Credits => {
            let black = [0., 0., 0., 1.];
            page.shade([0., 0., width, 240.], black, black);
            let k_bot = 0.82;
            let (w_bot, h_bot) = (320. * k_bot, 240. * k_bot);
            let bot_x = width - w_bot - 6.;
            page.part(
                true,
                [0., 0., 320., 240.],
                bot_x,
                (240. - h_bot) / 2.,
                k_bot,
            );
            let avail_logo = (bot_x - 14.).max(80.);
            let k_logo = (avail_logo / 368.).min(0.42);
            let (w_logo, h_logo) = (368. * k_logo, 204. * k_logo);
            page.part(
                false,
                [16., 12., 368., 204.],
                (bot_x - w_logo) / 2.,
                (240. - h_logo) / 2.,
                k_logo,
            );
        }
        Top::Other
            if !look.apart
                && !scene.bottom_3d
                && scene.backdrop.is_none()
                && black_edges(both)
                && !scene.pieces.is_empty() =>
        {
            // Day Title Card (`"Day Before"`, `"1st Day"`..`"8th Day"`) or transparent overlay on black
            // while the top screen displays the full-width sky/illustration: keep the top picture full-size,
            // lay a subtle feathered cinema band across the center, and additively glow the bottom title card
            // so opaque-black `RGB565` backing tiles never leave a hard box over the sky.
            let scale = (width / 400.).min(1.);
            if width > 400.5 {
                match look.beside {
                    Beside::Ambient => page.items.push(Item::Part {
                        below: false,
                        from: [0., 18., 400., 204.],
                        to: [0., 0., width, 240.],
                        light: 0.28,
                    }),
                    Beside::Red => page.red_panel([0., 0., width, 240.]),
                    Beside::Black => (),
                }
            }
            page.part(
                false,
                [0., 0., 400., 240.],
                (width - 400. * scale) / 2.,
                120. * (1. - scale),
                scale,
            );
            let mut peak = 0u8;
            for y in (64..164).step_by(10) {
                for x in (40..280).step_by(16) {
                    let c = both.bottom_at(x, y);
                    peak = peak.max(c[0]).max(c[1]).max(c[2]);
                }
            }
            let band_a = (peak as f32 / 255. * 0.72).clamp(0., 0.72);
            if band_a > 0.02 {
                let clear = [0.05, 0.005, 0.015, 0.];
                let dark = [0.05, 0.005, 0.015, band_a];
                let wing = (width * 0.16).min(68.);
                let core = (width - 2. * wing).max(0.);
                page.shade([0., 68., wing, 86.], clear, dark);
                page.shade([wing, 68., core, 86.], dark, dark);
                page.shade([wing + core, 68., wing, 86.], dark, clear);
                page.items.push(Item::Glow {
                    below: true,
                    from: [0., 36., 320., 168.],
                    to: [middle, 36., 320., 168.],
                    edge: 8.,
                });
            }
        }
        Top::Other if !look.apart => {
            match look.beside {
                Beside::Ambient => {
                    page.items.push(Item::Part {
                        below: false,
                        from: [0., 24., 400., 192.],
                        to: [0., 0., width, 120.],
                        light: 0.24,
                    });
                    page.items.push(Item::Part {
                        below: true,
                        from: [0., 24., 320., 192.],
                        to: [0., 120., width, 120.],
                        light: 0.24,
                    });
                }
                Beside::Red => page.red_panel([0., 0., width, 240.]),
                Beside::Black => {
                    page.shade([0., 0., width, 240.], [0., 0., 0., 1.], [0., 0., 0., 1.])
                }
            }
            page.items.push(Item::Feather {
                below: false,
                from: [0., 0., 400., 240.],
                to: [width / 2. - 100., 0., 200., 120.],
                left_edge: 6.,
                right_edge: 6.,
            });
            page.items.push(Item::Feather {
                below: true,
                from: [0., 0., 320., 240.],
                to: [width / 2. - 80., 120., 160., 120.],
                left_edge: 6.,
                right_edge: 6.,
            });
        }
        Top::Other => {
            match look.beside {
                Beside::Ambient => page.ambient_wings(),
                Beside::Red => page.red_panel([0., 0., width, 240.]),
                Beside::Black => (),
            }
            page.main(main);
            let k = spare / 400.;
            let th = 240. * k;
            page.part(false, [0., 0., 400., 240.], column, (240. - th) / 2., k);
        }
    }
    if look.overlay(top) {
        let dark = [0., 0., 0., 0.6];
        page.shade([0., 0., width, 240.], dark, dark);
        let k = (0.95 * width / 400.).min(0.95);
        page.part(
            false,
            [0., 0., 400., 240.],
            (width - 400. * k) / 2.,
            120. * (1. - k),
            k,
        );
    }
    page.items
}

/// Live classifier and HUD-bar diagnostics surfaced by the on-screen Debug Overlay (`F4`).
pub struct LayoutDiag {
    pub raw_top: Top,
    pub eff_top: Top,
    pub backdrop: &'static str,
    pub bottom_3d: bool,
    pub clock: u8,
    pub help: bool,
    pub turn: bool,
    pub members: u8,
}

pub fn inspect(top: Top, both: Option<&Both>, scene: &Scene) -> LayoutDiag {
    let eff_top = effective(top, both);
    let backdrop = match scene.backdrop {
        None => "None",
        Some(Backdrop::StoryPhoto(_)) => "StoryPhoto",
        Some(Backdrop::MenuWide(_, _)) => "MenuWide",
        Some(Backdrop::MenuSplit(_, _)) => "MenuSplit",
        Some(Backdrop::BattleArena { .. }) => "Battle3D",
    };
    let clock = both
        .and_then(|b| clock_bar_height(b).map(|h| h as u8))
        .unwrap_or(0);
    let help = both.is_some_and(|b| scene_has_help_bar(b, Some(scene)));
    let turn = both.is_some_and(has_turn_bar);
    let members = both.map_or(0, |b| status_members(b).len() as u8);
    LayoutDiag {
        raw_top: top,
        eff_top,
        backdrop,
        bottom_3d: scene.bottom_3d,
        clock,
        help,
        turn,
        members,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Top; 10] = [
        Top::Nothing,
        Top::Backdrop,
        Top::Status,
        Top::Member,
        Top::City,
        Top::Names,
        Top::Title,
        Top::Credits,
        Top::Alone,
        Top::Other,
    ];

    fn both(top: Vec<u8>, w: u32) -> Both {
        Both {
            top: (top.into(), w, w * 3 / 5),
            bottom: (vec![90; 320 * 240 * 4].into(), 320, 240),
        }
    }

    #[test]
    fn overlay_blocks_hidden_keyboard() {
        assert!(touch(Top::Names, None, None, 430., &Look::named("full")).is_none());
        for look in ["", "left", "both,full"] {
            assert!(touch(Top::Names, None, None, 430., &Look::named(look)).is_some());
        }
    }

    #[test]
    fn black_top_centers_dialog_and_black_bottom_shows_film_alone() {
        let dark_top = Both {
            top: (vec![0; 400 * 240 * 4].into(), 400, 240),
            bottom: (vec![90; 320 * 240 * 4].into(), 320, 240),
        };
        let film = Both {
            top: (vec![90; 400 * 240 * 4].into(), 400, 240),
            bottom: (vec![0; 320 * 240 * 4].into(), 320, 240),
        };
        for raw in [Top::Backdrop, Top::Title, Top::Other, Top::City] {
            assert_eq!(effective(raw, Some(&dark_top)), Top::Nothing);
        }
        assert_eq!(effective(Top::Other, Some(&film)), Top::Alone);
    }

    #[test]
    fn title_dialog_hides_logo_and_centers_prompt() {
        let mut bot = vec![90u8; 320 * 240 * 4];
        for y in 90..150 {
            for x in 12..308 {
                let at = (y * 320 + x) * 4;
                bot[at..at + 3].fill(8);
            }
        }
        let pair = Both {
            top: (vec![120; 400 * 240 * 4].into(), 400, 240),
            bottom: (bot.into(), 320, 240),
        };
        let width = fit(1280., 720.).width;
        let middle = (width - 320.) / 2.;
        let items = arrange(
            Top::Title,
            &pair,
            &Scene::default(),
            width,
            &Look::default(),
        );
        assert!(!items.iter().any(|i| matches!(i, Item::Glow { .. })));
        assert_eq!(
            touch(Top::Title, Some(&pair), None, width, &Look::default()),
            Some([middle, 0., 1.])
        );
    }

    #[test]
    fn paired_skill_rows_clear_names_and_footer() {
        let mut pixels = vec![0; 400 * 240 * 4];
        for x in MEMBERS.iter().take(2) {
            let at = (30 * 400 + *x as usize + 10) * 4;
            pixels[at..at + 3].fill(255);
        }
        let pair = both(pixels, 400);
        let scene = Scene::default();
        for w in [1280., 1680.] {
            let width = fit(w, 720.).width;
            for look in ["left", "right"] {
                let rows: Vec<_> = arrange(Top::Status, &pair, &scene, width, &Look::named(look))
                    .into_iter()
                    .filter_map(|item| match item {
                        Item::Part {
                            below: false, to, ..
                        } => Some(to),
                        _ => None,
                    })
                    .collect();
                assert_eq!(rows.len(), 11);
                for i in [4, 9] {
                    assert!(rows[i][1] + rows[i][3] <= rows[i + 1][1] + 0.001);
                }
            }
        }
    }

    #[test]
    fn everything_stays_inside() {
        let scene = Scene::default();
        for shape in [1.25, 4. / 3., 1.6, 16. / 9., 21. / 9., 32. / 9.] {
            let fit = fit(720. * shape, 720.);
            for colour in [[0, 0, 0, 255], [250; 4], [230, 230, 20, 255]] {
                let both = both(colour.repeat(400 * 240), 400);
                for names in [
                    "",
                    "left",
                    "full",
                    "left,full",
                    "both",
                    "black",
                    "red",
                    "apart",
                ] {
                    for top in ALL {
                        for item in arrange(top, &both, &scene, fit.width, &Look::named(names)) {
                            let (from, to, wide) = match item {
                                Item::Part {
                                    below, from, to, ..
                                }
                                | Item::Mirror {
                                    below, from, to, ..
                                }
                                | Item::Feather {
                                    below, from, to, ..
                                }
                                | Item::Glow {
                                    below, from, to, ..
                                } => (from, to, if below { 320. } else { 400. }),
                                Item::Sheet {
                                    sheet, from, to, ..
                                } => (from, to, sheet.size.0 as f32),
                                Item::Shade(to, ..) => ([0.; 4], to, 400.),
                                Item::Piece(_) => continue,
                            };
                            let inside = |r: [f32; 4], w: f32| {
                                r[0] > -0.1
                                    && r[1] > -0.1
                                    && r[0] + r[2] < w + 0.1
                                    && r[1] + r[3] < 240.1
                            };
                            let at = format!("{top:?} {names:?} at {shape}: {from:?} to {to:?}");
                            assert!(inside(from, wide), "beyond the screen: {at}");
                            assert!(inside(to, fit.width), "beyond the picture: {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn portrait_face_patch_tracks_parent_bust() {
        use crate::pieces::{Corner, Sheet};
        let quad = |size: (u32, u32), format: u32, [l, t, r, b]: [f32; 4]| Piece {
            sheet: Sheet {
                address: 0x2000_0000,
                size,
                format,
            },
            style: Style::Picture,
            clip: None,
            verts: [
                Corner {
                    at: [l, t],
                    color: [1.; 4],
                    uv: [0., 0.],
                },
                Corner {
                    at: [l, b],
                    color: [1.; 4],
                    uv: [0., 1.],
                },
                Corner {
                    at: [r, t],
                    color: [1.; 4],
                    uv: [1., 0.],
                },
                Corner {
                    at: [r, t],
                    color: [1.; 4],
                    uv: [1., 0.],
                },
                Corner {
                    at: [l, b],
                    color: [1.; 4],
                    uv: [0., 1.],
                },
                Corner {
                    at: [r, b],
                    color: [1.; 4],
                    uv: [1., 1.],
                },
            ],
        };
        let mut pieces = vec![
            // Left speaker (`bu_*_a_0`, `bu_*_a_1`, `bu_*_b` eye/mouth patch)
            quad((128, 256), 0, [0., 22., 128., 240.]),
            quad((32, 256), 0, [128., 22., 152., 240.]),
            quad((128, 64), 0, [42., 70., 90., 112.]),
            // Right speaker (`bu_*_a_0`, `bu_*_a_1`, `bu_*_b` eye/mouth patch)
            quad((128, 256), 0, [168., 22., 296., 240.]),
            quad((32, 256), 0, [296., 22., 320., 240.]),
            quad((128, 64), 0, [224., 68., 272., 110.]),
        ];
        let width = 240. * 16. / 9.;
        let (dx, has_left, has_right) = Page::portrait_offsets(&pieces, None, width);
        assert!(has_left && has_right);
        assert_eq!(dx[0], Some(0.));
        assert_eq!(dx[1], dx[0]);
        assert_eq!(dx[2], dx[0], "left face patch must track left bust");
        let spare = width - 320.;
        assert!((dx[3].unwrap() - spare).abs() < 1e-4);
        assert_eq!(dx[4], dx[3]);
        assert_eq!(dx[5], dx[3], "right face patch must track right bust");

        // The rest of a scene, in the game's order and places.
        let death_clock = |x: f32| {
            [
                quad((64, 64), 4, [x, 25., x + 32., 57.]),
                quad((64, 64), 4, [x + 41., 32., x + 51., 48.]),
            ]
        };
        pieces.splice(6..6, death_clock(283.));
        // The unused second digit waits beyond the left edge of the 3DS screen.
        pieces.splice(3..3, death_clock(-87.));
        // Corner of an item picture, and a marker of the city map.
        pieces.insert(0, quad((32, 32), 2, [177., 109., 209., 141.]));
        pieces.insert(1, quad((256, 256), 2, [208., 49., 224., 73.]));
        let window = pieces.len();
        pieces.extend([
            quad((128, 128), 2, [0., 0., 128., 21.]),
            quad((128, 128), 2, [18., 4., 28., 16.]),
            quad((128, 128), 2, [8., 176., 56., 232.]),
            quad((128, 128), 2, [245., 176., 313., 236.]),
            quad((128, 128), 2, [197., 176., 245., 206.]),
            quad((64, 32), 2, [5., 174., 13., 182.]),
            quad((64, 32), 2, [308., 174., 316., 181.]),
            quad((64, 32), 2, [13., 174., 308., 177.]),
        ]);
        // The same without the clock bar: the window has to end the character by itself.
        let mut no_clock = pieces.clone();
        no_clock.drain(window..window + 2);
        for pieces in [pieces, no_clock] {
            let (dx, ..) = Page::portrait_offsets(&pieces, None, width);
            assert_eq!(dx[..2], [None; 2], "item picture and map marker stay");
            assert_eq!(dx[2..7], [Some(0.); 5], "left character moves as one");
            assert!(dx[7..window].iter().all(|d| *d == dx[7] && d.unwrap() > 0.));
            assert!(
                dx[window..].iter().all(Option::is_none),
                "the window stays in one piece"
            );
        }
    }

    #[test]
    #[ignore = "needs a picture of the game"]
    fn three_members() {
        let file = std::fs::read(std::env::var("TOP").unwrap()).unwrap();
        let end = file
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .nth(2)
            .unwrap()
            .0
            + 1;
        let head = String::from_utf8_lossy(&file[..end]).into_owned();
        let w: usize = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        let mut top: Vec<u8> = file[end..]
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        let k = w / 400;
        let (a, b, n) = (
            (MEMBERS[0] * k as f32) as usize,
            (MEMBERS[2] * k as f32) as usize,
            MEMBER as usize * k,
        );
        for y in 20 * k..218 * k {
            let row = y * w * 4;
            top.copy_within(row + a * 4..row + (a + n) * 4, row + b * 4);
        }
        let mut stage = crate::stage::in_memory(1280, 720).unwrap();
        let both = super::tests::both(top, w as u32);
        let items = arrange(
            Top::Status,
            &both,
            &Scene::default(),
            fit(1280., 720.).width,
            &Look::default(),
        );
        stage.draw(&both, &items).unwrap();
        stage
            .canvas
            .read_pixels(None)
            .unwrap()
            .save_bmp("work/three.bmp")
            .unwrap();
    }
}
