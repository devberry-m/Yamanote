//! Classifies what the game is showing and captures clean VRAM backdrop/chrome sheets and 2D quads.
use crate::pieces::{self, BottomKind, Draw2D, Piece, Sheet};
use std::sync::Mutex;
use zakuro_core::System;
use zakuro_gpu::{registers::*, shader::*, texture::TextureFormat, Gpu};

/// The framebuffer size of each screen, as the GPU's register has it.
const TOP: u32 = 0x0118_f0f0;
const BOTTOM: u32 = 0x0113_f0f0;

/// What the top screen has to tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Top {
    /// Nothing, or an empty backdrop outside an active panel screen.
    #[default]
    Nothing,
    /// Active battle or panel transition with only the red backdrop above.
    Backdrop,
    /// Battle: the status of a team.
    Status,
    /// One member of a team in detail, next to a large portrait.
    Member,
    /// The city with the party.
    City,
    /// The names typed on the bottom screen's keyboard.
    Names,
    Title,
    /// Staff credits: the game logo above and staff names below.
    Credits,
    /// The bottom screen is empty: a film, day card or logo.
    Alone,
    /// A tall dual-screen scene such as an ending.
    Other,
}

/// Clean background sheet drawn behind a 2D scene, menu, or first-person skirmish battle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backdrop {
    /// 2D visual-novel location photograph (`Data/Tex/Bg/bg_*_0.cmp`, `320x240` in `512x256`).
    StoryPhoto(Sheet),
    /// Single `512x256` red cyber-circuit menu backdrop and its populated width (`320.` or `400.`).
    MenuWide(Sheet, f32),
    /// Split `256x240` (+ optional right strip and its populated width) red cyber-circuit menu backdrop.
    MenuSplit(Sheet, Option<(Sheet, f32)>),
    /// First-person skirmish battle street arena (`Data/Tex/Battle/battle*.cmp`, `480x400` in `512x512`).
    BattleArena {
        sheet: Sheet,
        u: [f32; 2],
        v: [f32; 2],
    },
}

/// Extracted 2D layers and clean VRAM textures for widescreen single-screen composition.
#[derive(Clone, Default)]
pub struct Scene {
    pub pieces: Vec<Piece>,
    pub backdrop: Option<Backdrop>,
    pub bar: Option<Sheet>,
    pub bottom_3d: bool,
    pub top_draws: usize,
    pub bottom_draws: usize,
}

#[derive(Default)]
struct FrameDraws {
    top: Vec<Sheet>,
    bottom: Vec<Sheet>,
    bottom_2d: Vec<Draw2D>,
    bottom_3d: bool,
    above: usize,
    below: usize,
}

static SEEN: Mutex<FrameDraws> = Mutex::new(FrameDraws {
    top: Vec::new(),
    bottom: Vec::new(),
    bottom_2d: Vec::new(),
    bottom_3d: false,
    above: 0,
    below: 0,
});

fn push_sheet(list: &mut Vec<Sheet>, r: &[u32]) {
    if r[REG_TEXTURE_CONFIG] & 1 == 1 {
        let size = r[REG_TEXTURE0_DIMENSIONS];
        let sheet = Sheet {
            address: r[REG_TEXTURE0_ADDRESS] * 8,
            size: (size >> 16, size & 0xffff),
            format: r[REG_TEXTURE0_FORMAT] & 15,
        };
        if !list.contains(&sheet) {
            list.push(sheet);
        }
    }
}

pub(crate) fn see(r: &[u32], vs: &ShaderUnit) -> Option<[(usize, Vec4); 2]> {
    let mut seen = SEEN.lock().ok()?;
    match r[REG_FRAMEBUFFER_DIMENSIONS] {
        BOTTOM => {
            seen.below += 1;
            push_sheet(&mut seen.bottom, r);
            match pieces::inspect_bottom(r, vs) {
                BottomKind::Quad(draw) => seen.bottom_2d.push(*draw),
                BottomKind::Scene3D => seen.bottom_3d = true,
                BottomKind::Other => (),
            }
        }
        TOP => {
            seen.above += 1;
            push_sheet(&mut seen.top, r);
        }
        _ => (),
    }
    None
}

/// Keep an eye on the draws from now on.
pub fn watch(gpu: &mut Gpu) {
    gpu.draw_uniforms = Some(see);
}

/// A picture's fingerprint, the same as `tools/names.py --marks` prints.
fn mark(bytes: &[u8]) -> u64 {
    let (words, _) = bytes.as_chunks::<8>();
    words.iter().fold(bytes.len() as u64, |h, w| {
        (h ^ u64::from_le_bytes(*w))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_left(29)
    })
}

/// Interface/common_bar_01: shared top clock/status & bottom HELP bar atlas.
const COMMON_BAR: u64 = 0xa958_9637_70db_caea;
/// status/st_bg: red cyber-grid backdrop.
const ST_BG: u64 = 0x20a1_43c8_7274_dd3e;
/// save/SAVE_LOAD_bg: 400x240 dark red cyber-circuit backdrop.
const SAVE_LOAD_BG: u64 = 0x74c1_60f9_950e_6a5a;
/// Interval/interval_map_0: Tokyo city map upper sheet (`512x256`).
const CITY_MAP_0: u64 = 0xffe0_7234_b4b5_1a44;
/// All `400x240` wide menu backdrops in `512x256` RGBA5551 (`bg_default_01_01`, `bg_comp_01_01`, `fusion_bg_400`).
const MENU_WIDE_512: [u64; 3] = [
    0xd541_5a37_af7d_4f2a,
    0x421f_9caf_af69_0e95,
    0xc58f_4345_8962_9c3f,
];
/// All `320x240` menu backdrops in `512x256` RGBA5551 (`bg_default_01_02_0`, `bg_comp_01_02_0`).
const MENU_NARROW_512: [u64; 2] = [0xbe89_b425_2a75_1680, 0x3e06_b358_8980_46af];
/// All `256x256` split cyber-circuit menu backdrops (`bg_comp_01_02_0`, `st_bg`, `fusion_bg_01_0`, `new_tex/st_bg`).
const MENU_SPLIT_256: [u64; 4] = [
    0xa668_82c5_cc14_74f7,
    ST_BG,
    0x4c02_deff_0cac_04b9,
    0xcf50_c5cc_d0f2_0892,
];

/// Pictures that tell what a screen is for, by fingerprint. None for those without a meaning.
const KNOWN: &[(u64, Option<Top>)] = &[
    // status/st_frame
    (0xe6f4_9840_f6f2_d347, Some(Top::Status)),
    // Interval/top/interval_bg_01
    (0xa7ae_9edc_23ec_85d6, Some(Top::City)),
    // Name/name_tex_05_0
    (0xe7b3_abd1_8153_8352, Some(Top::Names)),
    // title/title_rogo_line
    (0x427e_7698_42ef_43e6, Some(Top::Title)),
    // Staffroll_3DS/staffroll_title_t
    (0x4f0b_aaf4_f7cf_3d2f, Some(Top::Credits)),
    // atlus_logo
    (0xc3f7_2aac_872f_c7db, Some(Top::Alone)),
    // status/st_bg
    (ST_BG, Some(Top::Backdrop)),
    // save/SAVE_LOAD_bg
    (SAVE_LOAD_BG, None),
    // save/save_character
    (0x690e_0ab0_93d4_fcc0, None),
    // Interface/common_bar_01
    (COMMON_BAR, None),
];

/// Remembers the last answer, because the game does not draw on every frame.
#[derive(Default)]
pub struct Screens {
    pub top: Top,
    pub scene: Scene,
    top_large: bool,
    member_grace: u8,
    raw: Vec<u8>,
}

fn is_menu_backdrop(print: u64) -> bool {
    MENU_WIDE_512.contains(&print)
        || MENU_NARROW_512.contains(&print)
        || MENU_SPLIT_256.contains(&print)
        || print == SAVE_LOAD_BG
}

impl Screens {
    fn read_sheet(&mut self, s: &mut System, sheet: Sheet) -> bool {
        let bits = TextureFormat::from_raw(sheet.format).bits_per_pixel();
        let len = (sheet.size.0 * sheet.size.1 * bits / 8) as usize;
        self.raw.resize(len, 0);
        if (0x1800_0000..0x1860_0000).contains(&sheet.address) {
            s.sync_gpu(sheet.address + 0x0700_0000, len as u32);
        }
        s.memory.read_physical(sheet.address, &mut self.raw)
    }

    fn fingerprint(&mut self, s: &mut System, sheet: Sheet) -> Option<u64> {
        self.read_sheet(s, sheet).then(|| mark(&self.raw))
    }

    /// Look at what was drawn during the last frame.
    pub fn look(&mut self, s: &mut System) {
        let Ok(draws) = SEEN.lock().map(|mut seen| std::mem::take(&mut *seen)) else {
            return;
        };
        if draws.above == 0 && draws.below == 0 {
            return;
        }
        let mut bar = None;
        let mut save_bg = None;
        for &sheet in &draws.bottom {
            match self.fingerprint(s, sheet) {
                Some(COMMON_BAR) => bar = Some(sheet),
                Some(SAVE_LOAD_BG) => save_bg = Some(sheet),
                _ => (),
            }
        }
        let bottom_has_content = !draws.bottom.is_empty() || draws.bottom_3d;

        let mut top_st_bg = None;
        let mut found = if draws.above == 0 {
            // The top framebuffer was not touched on this tick; keep its previous classification
            // unless a `Top::Alone` panorama just gained visible textured bottom-screen content.
            if self.top == Top::Alone && bottom_has_content {
                if self.top_large {
                    Top::Other
                } else {
                    Top::Nothing
                }
            } else {
                self.top
            }
        } else {
            let mut kind = Top::Nothing;
            let mut large = false;
            for sheet in draws.top {
                let Some(print) = self.fingerprint(s, sheet) else {
                    continue;
                };
                if print == ST_BG {
                    top_st_bg = Some(sheet);
                }
                match KNOWN.iter().find(|k| k.0 == print) {
                    Some((_, Some(Top::Backdrop))) if kind != Top::Nothing => (),
                    Some((_, Some(top))) => kind = *top,
                    Some((_, None)) => (),
                    None if is_menu_backdrop(print) => {
                        if kind == Top::Nothing {
                            kind = Top::Backdrop;
                        }
                    }
                    None => large |= sheet.size.0 * sheet.size.1 > 512 * 64 && sheet.format != 8,
                }
            }
            self.top_large = large;
            match kind {
                Top::Status if large => Top::Member,
                Top::Nothing | Top::Backdrop if large => Top::Other,
                Top::Backdrop
                    if !(bar.is_some()
                        && matches!(self.top, Top::Status | Top::Member | Top::Backdrop)) =>
                {
                    Top::Nothing
                }
                known => known,
            }
        };

        // Ignore untextured solid-black clear quads on the bottom screen during films/openings.
        if !bottom_has_content
            && (draws.below == 0 || matches!(self.top, Top::Alone | Top::Nothing))
            && matches!(found, Top::Nothing | Top::Other)
        {
            found = Top::Alone;
        }

        // Scrolling through demons in 2D menus (`Teams`, `Fusion`, `Compendium`, `Auction`) takes 2-4 frames
        // to decompress the next full-body sprite; hold `Top::Member` briefly so the panel never snaps away.
        if found == Top::Member {
            self.member_grace = 6;
        } else if self.top == Top::Member
            && self.member_grace > 0
            && !draws.bottom_3d
            && (bar.is_some() || self.scene.bar.is_some())
            && matches!(found, Top::Status | Top::Backdrop)
        {
            self.member_grace -= 1;
            found = Top::Member;
        } else {
            self.member_grace = 0;
        }

        if found != self.top {
            log::debug!("the top screen is {found:?}");
        }
        self.top = found;

        // The game renders at 30 FPS inside a 60 Hz loop; preserve the last bottom-screen scene
        // across intermediate VBlanks where `draws.below == 0` unless we entered `Top::Alone`.
        if draws.below == 0 || (!bottom_has_content && found == Top::Alone) {
            if found == Top::Alone {
                self.scene = Scene {
                    top_draws: draws.above,
                    bottom_draws: draws.below,
                    ..Scene::default()
                };
            }
            return;
        }

        let pieces = if draws.bottom_3d {
            Vec::new()
        } else {
            pieces::decode(s, &draws.bottom_2d)
        };
        let backdrop = self
            .detect_backdrop(s, found, &pieces, save_bg, top_st_bg, draws.bottom_3d)
            .or_else(|| {
                (!draws.bottom_3d && !pieces.is_empty() && found != Top::City)
                    .then_some(self.scene.backdrop)
                    .flatten()
            });
        self.scene = Scene {
            pieces,
            backdrop,
            bar: bar.or(self.scene.bar),
            bottom_3d: draws.bottom_3d,
            top_draws: draws.above,
            bottom_draws: draws.below,
        };
    }

    fn detect_backdrop(
        &mut self,
        s: &mut System,
        top: Top,
        pieces: &[Piece],
        save_bg: Option<Sheet>,
        top_st_bg: Option<Sheet>,
        bottom_3d: bool,
    ) -> Option<Backdrop> {
        if !bottom_3d {
            for (idx, first) in pieces.iter().enumerate() {
                if first.style != pieces::Style::Picture {
                    continue;
                }
                let [l, t, r, b] = first.bounds();
                let (w, h) = (r - l, b - t);
                match first.sheet.size {
                    (512, 512) if first.sheet.format == 2 && w >= 300. && h >= 220. => {
                        let [u0, v0, u1, v1] = first.uv_bounds();
                        return Some(Backdrop::BattleArena {
                            sheet: first.sheet,
                            u: [u0, u1],
                            v: [v0, v1],
                        });
                    }
                    (512 | 1024, 256) if first.sheet.format == 2 && w >= 300. && h >= 200. => {
                        if let Some(print) = self.fingerprint(s, first.sheet) {
                            if MENU_WIDE_512.contains(&print) {
                                return Some(Backdrop::MenuWide(first.sheet, 400.));
                            }
                            if MENU_NARROW_512.contains(&print) {
                                return Some(Backdrop::MenuWide(first.sheet, 320.));
                            }
                            if print == SAVE_LOAD_BG {
                                // Keep looking in case a brighter `bg_default_01` layer sits over `SAVE_LOAD_bg`.
                                continue;
                            }
                            if print == CITY_MAP_0 || top == Top::City {
                                return None;
                            }
                        }
                        return Some(Backdrop::StoryPhoto(first.sheet));
                    }
                    (256, 256)
                        if first.sheet.format == 2
                            && w >= 240.
                            && h >= 200.
                            && self
                                .fingerprint(s, first.sheet)
                                .is_some_and(|p| MENU_SPLIT_256.contains(&p)) =>
                    {
                        let second = pieces
                            .iter()
                            .skip(idx + 1)
                            .take(3)
                            .find(|p| {
                                p.style == pieces::Style::Picture
                                    && p.sheet.format == 2
                                    && p.sheet.size.1 == 256
                                    && matches!(p.sheet.size.0, 64 | 128)
                                    && p.bounds()[0] >= 240.
                            })
                            .map(|p| {
                                let [pl, _, pr, _] = p.bounds();
                                let [_, _, u1, _] = p.uv_bounds();
                                let uv_w = u1 * p.sheet.size.0 as f32;
                                let vis_w = (pr.min(320.) - pl).min(uv_w);
                                (p.sheet, vis_w.clamp(32., p.sheet.size.0 as f32))
                            });
                        return Some(Backdrop::MenuSplit(first.sheet, second));
                    }
                    _ => (),
                }
            }
        }
        if let Some(sheet) = save_bg {
            return Some(Backdrop::MenuWide(sheet, 400.));
        }
        top_st_bg.map(|sheet| Backdrop::MenuSplit(sheet, None))
    }
}
