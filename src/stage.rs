//! Draws the finished widescreen picture from guest framebuffers, cached VRAM sheets, and 2D pieces.
use crate::{
    layout::{self, Item},
    pieces::{Sheet, Style},
    screens::{Backdrop, Scene},
    Result,
};
use sdl3::{
    pixels::{Color, FColor, PixelFormat},
    rect::Rect,
    render::{
        BlendMode, Canvas, FPoint, FRect, RenderTarget, ScaleMode, Texture, TextureCreator, Vertex,
    },
    surface::{Surface, SurfaceContext},
    sys::pixels::SDL_PIXELFORMAT_RGBA32,
};
use std::collections::HashMap;
use zakuro_common::Screen;
use zakuro_core::System;
use zakuro_gpu::{raster::decode_texture, texture::TextureFormat};

/// The pictures of the two screens as the game finished them.
pub struct Both {
    pub top: zakuro_core::Screen,
    pub bottom: zakuro_core::Screen,
}

impl Both {
    pub fn read(s: &mut System) -> Self {
        Self {
            top: s.read_screen_scaled(Screen::Top),
            bottom: s.read_screen_scaled(Screen::Bottom),
        }
    }

    /// The colour at a place on the top screen, in 3DS pixels.
    pub fn top_at(&self, x: u32, y: u32) -> [u8; 3] {
        let (pixels, w, h) = &self.top;
        let at = ((y * h / 240) * w + x * w / 400) as usize * 4;
        pixels
            .get(at..at + 3)
            .map_or([0; 3], |p| [p[0], p[1], p[2]])
    }

    /// The colour at a place on the bottom screen, in 3DS pixels.
    pub fn bottom_at(&self, x: u32, y: u32) -> [u8; 3] {
        let (pixels, w, h) = &self.bottom;
        let at = ((y * h / 240) * w + x * w / 320) as usize * 4;
        pixels
            .get(at..at + 3)
            .map_or([0; 3], |p| [p[0], p[1], p[2]])
    }
}

struct Loaded {
    print: u64,
    texture: Texture<'static>,
}

pub struct Stage<T: RenderTarget + 'static> {
    pub canvas: Canvas<T>,
    creator: &'static TextureCreator<T::Context>,
    sheets: HashMap<(Sheet, bool), Loaded>,
    raw: Vec<u8>,
    /// Enlarge the picture without softening it.
    pub sharp: bool,
}

/// A stage without a window, for tests.
pub fn in_memory(w: u32, h: u32) -> Result<Stage<Surface<'static>>> {
    let format = PixelFormat::try_from(SDL_PIXELFORMAT_RGBA32)?;
    let canvas = Surface::new(w, h, format)?.into_canvas()?;
    let creator: TextureCreator<SurfaceContext<'static>> = canvas.texture_creator();
    Ok(Stage::new(canvas, creator))
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let mix = |h: u64, w: u64| (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    let h = words
        .iter()
        .fold(bytes.len() as u64, |h, w| mix(h, u64::from_le_bytes(*w)));
    rest.iter().fold(h, |h, &b| mix(h, b as u64))
}

const QUAD: [u8; 6] = [0, 1, 2, 2, 1, 3];
const TRIS: [u8; 6] = [0, 1, 2, 3, 4, 5];

impl<T: RenderTarget + 'static> Stage<T> {
    pub fn new(canvas: Canvas<T>, creator: TextureCreator<T::Context>) -> Self {
        let creator = Box::leak(Box::new(creator));
        Self {
            canvas,
            creator,
            sheets: HashMap::new(),
            raw: Vec::new(),
            sharp: false,
        }
    }

    fn scale_mode(&self) -> ScaleMode {
        if self.sharp {
            ScaleMode::Nearest
        } else {
            ScaleMode::Linear
        }
    }

    fn texture(&self, (pixels, w, h): &zakuro_core::Screen) -> Result<Texture<'static>> {
        // Guest 3DS LCD screens are opaque; force alpha to 255 so leftover PICA200 framebuffer alpha
        // never turns pixels transparent under `BlendMode::Blend` (`Item::Feather`).
        let mut opaque = pixels.to_vec();
        for p in opaque.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        self.rgba_texture(&opaque, *w, *h)
    }

    fn rgba_texture(&self, pixels: &[u8], w: u32, h: u32) -> Result<Texture<'static>> {
        let format = PixelFormat::try_from(SDL_PIXELFORMAT_RGBA32)?;
        let mut t = self.creator.create_texture_static(format, w, h)?;
        t.set_scale_mode(self.scale_mode());
        t.set_blend_mode(BlendMode::Blend);
        t.update(None, pixels, w as usize * 4)?;
        Ok(t)
    }

    fn ensure_sheet(&mut self, s: &mut System, sheet: Sheet, as_text: bool) -> Result<()> {
        if sheet.size.0 == 0 || sheet.size.1 == 0 {
            return Ok(());
        }
        let key = (sheet, as_text);
        let format = TextureFormat::from_raw(sheet.format);
        let (w, h) = sheet.size;
        let len = (w * h * format.bits_per_pixel() / 8) as usize;
        self.raw.resize(len, 0);
        if (0x1800_0000..0x1860_0000).contains(&sheet.address) {
            s.sync_gpu(sheet.address + 0x0700_0000, len as u32);
        }
        if !s.memory.read_physical(sheet.address, &mut self.raw) {
            return Ok(());
        }
        let print = fingerprint(&self.raw);
        if self.sheets.get(&key).is_some_and(|l| l.print == print) {
            return Ok(());
        }
        let mut decoded = vec![[0u8; 4]; (w * h) as usize];
        if !decode_texture(format, w, h, &self.raw, &mut decoded) {
            return Ok(());
        }
        if as_text {
            for p in &mut decoded {
                p[..3].fill(255);
            }
        }
        // PICA200 places `v = 0` at row `h - 1` of `decode_texture`; flip rows once so `v = 0..1`
        // and upright `[x, y, w, h]` sheet crops both read right-side up.
        let mut upright = vec![[0u8; 4]; (w * h) as usize];
        let wu = w as usize;
        for row in 0..h as usize {
            let src = (h as usize - 1 - row) * wu;
            upright[row * wu..(row + 1) * wu].copy_from_slice(&decoded[src..src + wu]);
        }
        let texture = self.rgba_texture(upright.as_flattened(), w, h)?;
        self.sheets.insert(key, Loaded { print, texture });
        Ok(())
    }

    /// Decodes and caches any guest VRAM textures referenced by `scene`.
    pub fn load_scene(&mut self, s: &mut System, scene: &Scene) -> Result<()> {
        if self.sheets.len() > 256 {
            self.sheets.clear();
        }
        let mut seen = HashMap::new();
        for p in &scene.pieces {
            if p.style != Style::Solid {
                let as_text = p.style == Style::Text;
                if seen.insert((p.sheet, as_text), ()).is_none() {
                    self.ensure_sheet(s, p.sheet, as_text)?;
                }
            }
        }
        if let Some(bar) = scene.bar {
            self.ensure_sheet(s, bar, false)?;
        }
        if let Some(backdrop) = scene.backdrop {
            match backdrop {
                Backdrop::StoryPhoto(sh)
                | Backdrop::MenuWide(sh, _)
                | Backdrop::BattleArena { sheet: sh, .. } => {
                    self.ensure_sheet(s, sh, false)?;
                }
                Backdrop::MenuSplit(a, b) => {
                    self.ensure_sheet(s, a, false)?;
                    if let Some((b, _)) = b {
                        self.ensure_sheet(s, b, false)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// All places are in a picture 240 high.
    pub fn draw(&mut self, both: &Both, items: &[Item]) -> Result<()> {
        let (w, h) = self.canvas.output_size()?;
        let fit = layout::fit(w as f32, h as f32);
        let (k, left, above) = (fit.scale, fit.left, fit.top);
        let mode = self.scale_mode();
        self.canvas.set_clip_rect(None);
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        self.canvas.set_blend_mode(BlendMode::Blend);
        let mut top = self.texture(&both.top)?;
        let mut bottom = self.texture(&both.bottom)?;
        for item in items {
            let place =
                |[x, y, w, h]: [f32; 4]| FRect::new(left + x * k, above + y * k, w * k, h * k);
            match item {
                Item::Part {
                    below,
                    from,
                    to,
                    light,
                }
                | Item::Mirror {
                    below,
                    from,
                    to,
                    light,
                } => {
                    let t = if *below { &mut bottom } else { &mut top };
                    let from = inside(t, *below, *from);
                    t.set_blend_mode(BlendMode::None);
                    let c = (light * 255.) as u8;
                    t.set_color_mod(c, c, c);
                    t.set_alpha_mod(255);
                    let mirror = matches!(item, Item::Mirror { .. });
                    let to = place(*to);
                    self.canvas.copy_ex(t, from, to, 0., None, mirror, false)?;
                }
                Item::Feather {
                    below,
                    from,
                    to,
                    left_edge,
                    right_edge,
                } => {
                    let t = if *below { &mut bottom } else { &mut top };
                    let (tw, th) = (t.width() as f32, t.height() as f32);
                    let src = inside(t, *below, *from);
                    let dst = place(*to);
                    let le = (left_edge * k).clamp(0., dst.w * 0.49);
                    let re = (right_edge * k).clamp(0., dst.w * 0.49);
                    let x_l0 = dst.x.round();
                    let x_l1 = (dst.x + le).round();
                    let x_r0 = (dst.x + dst.w - re).round();
                    let x_r1 = (dst.x + dst.w).round();
                    let y0 = dst.y.round();
                    let y1 = (dst.y + dst.h).round();
                    let total_w = (x_r1 - x_l0).max(1.);
                    let mid_w = (x_r0 - x_l1).max(0.);
                    if mid_w > 0.5 {
                        let frac_l = (x_l1 - x_l0) / total_w;
                        let frac_w = mid_w / total_w;
                        t.set_blend_mode(BlendMode::None);
                        t.set_color_mod(255, 255, 255);
                        t.set_alpha_mod(255);
                        self.canvas.copy_ex(
                            t,
                            FRect::new(src.x + frac_l * src.w, src.y, frac_w * src.w, src.h),
                            FRect::new(x_l1, y0, mid_w, (y1 - y0).max(1.)),
                            0.,
                            None,
                            false,
                            false,
                        )?;
                    }
                    t.set_blend_mode(BlendMode::Blend);
                    t.set_color_mod(255, 255, 255);
                    t.set_alpha_mod(255);
                    for (x0, x1, a0, a1) in [(x_l0, x_l1, 0., 0.996), (x_r0, x_r1, 0.996, 0.)] {
                        if x1 - x0 <= 0.5 {
                            continue;
                        }
                        let u0 = (src.x + ((x0 - x_l0) / total_w) * src.w) / tw;
                        let u1 = (src.x + ((x1 - x_l0) / total_w) * src.w) / tw;
                        let v0 = src.y / th;
                        let v1 = (src.y + src.h) / th;
                        let v = [
                            Vertex {
                                position: FPoint::new(x0, y0),
                                color: FColor::RGBA(1., 1., 1., a0),
                                tex_coord: FPoint::new(u0, v0),
                            },
                            Vertex {
                                position: FPoint::new(x0, y1),
                                color: FColor::RGBA(1., 1., 1., a0),
                                tex_coord: FPoint::new(u0, v1),
                            },
                            Vertex {
                                position: FPoint::new(x1, y0),
                                color: FColor::RGBA(1., 1., 1., a1),
                                tex_coord: FPoint::new(u1, v0),
                            },
                            Vertex {
                                position: FPoint::new(x1, y1),
                                color: FColor::RGBA(1., 1., 1., a1),
                                tex_coord: FPoint::new(u1, v1),
                            },
                        ];
                        self.canvas.render_geometry(&v, Some(t), &QUAD)?;
                    }
                }
                Item::Sheet {
                    sheet,
                    from,
                    to,
                    light,
                    flip_y,
                } => {
                    let Some(loaded) = self.sheets.get_mut(&(*sheet, false)) else {
                        continue;
                    };
                    loaded.texture.set_scale_mode(mode);
                    loaded.texture.set_blend_mode(BlendMode::Blend);
                    let c = (light * 255.) as u8;
                    loaded.texture.set_color_mod(c, c, c);
                    loaded.texture.set_alpha_mod(255);
                    let src = FRect::new(from[0], from[1], from[2], from[3]);
                    let dst = place(*to);
                    self.canvas
                        .copy_ex(&loaded.texture, src, dst, 0., None, false, *flip_y)?;
                }
                Item::Piece(p) => {
                    if let Some([cl, ct, cr, cb]) = p.clip {
                        let rx = (left + cl * k).floor() as i32;
                        let ry = (above + ct * k).floor() as i32;
                        let rw = ((cr - cl) * k).ceil().max(1.) as u32;
                        let rh = ((cb - ct) * k).ceil().max(1.) as u32;
                        self.canvas.set_clip_rect(Rect::new(rx, ry, rw, rh));
                    }
                    if p.style == Style::Solid {
                        let v = p.verts.map(|c| Vertex {
                            position: FPoint::new(left + c.at[0] * k, above + c.at[1] * k),
                            color: FColor::RGBA(c.color[0], c.color[1], c.color[2], c.color[3]),
                            tex_coord: FPoint::new(0., 0.),
                        });
                        self.canvas.render_geometry(&v, None, &TRIS)?;
                    } else if let Some(loaded) =
                        self.sheets.get_mut(&(p.sheet, p.style == Style::Text))
                    {
                        // Packed 9-slice UI sprite atlases (`128x128`, `128x64`, `64x64`, `32x32`) place
                        // adjacent tiles edge-to-edge; nearest filtering prevents neighbor-texel seam bleed.
                        let piece_mode = if p.style == Style::Picture
                            && p.sheet.format != 0
                            && p.sheet.size.0 <= 256
                            && p.sheet.size.1 <= 128
                        {
                            ScaleMode::Nearest
                        } else {
                            mode
                        };
                        loaded.texture.set_scale_mode(piece_mode);
                        loaded.texture.set_blend_mode(BlendMode::Blend);
                        if let Some(rq) = p.as_rect() {
                            let to_u8 = |f: f32| (f.clamp(0., 1.) * 255.).round() as u8;
                            loaded.texture.set_color_mod(
                                to_u8(rq.color[0]),
                                to_u8(rq.color[1]),
                                to_u8(rq.color[2]),
                            );
                            loaded.texture.set_alpha_mod(to_u8(rq.color[3]));
                            let (tw, th) = (
                                loaded.texture.width() as f32,
                                loaded.texture.height() as f32,
                            );
                            let (mut sx, mut sy, mut sw, mut sh) =
                                (rq.uv[0] * tw, rq.uv[1] * th, rq.uv[2] * tw, rq.uv[3] * th);
                            if piece_mode == ScaleMode::Nearest {
                                if rq.rect[2] > sw * 1.5 && sw >= 2. {
                                    sx += 0.5;
                                    sw -= 1.;
                                } else {
                                    sx += 0.05;
                                    sw = (sw - 0.1).max(0.5);
                                }
                                if rq.rect[3] > sh * 1.5 && sh >= 2. {
                                    sy += 0.5;
                                    sh -= 1.;
                                } else {
                                    sy += 0.05;
                                    sh = (sh - 0.1).max(0.5);
                                }
                            }
                            let src = FRect::new(sx, sy, sw, sh);
                            let snap = |[x, y, w, h]: [f32; 4]| {
                                let x0 = (left + x * k).round();
                                let y0 = (above + y * k).round();
                                let x1 = (left + (x + w) * k).round();
                                let y1 = (above + (y + h) * k).round();
                                FRect::new(x0, y0, (x1 - x0).max(0.), (y1 - y0).max(0.))
                            };
                            let dst = snap(rq.rect);
                            self.canvas.copy_ex(
                                &loaded.texture,
                                src,
                                dst,
                                0.,
                                None,
                                rq.flip_x,
                                rq.flip_y,
                            )?;
                        } else {
                            loaded.texture.set_color_mod(255, 255, 255);
                            loaded.texture.set_alpha_mod(255);
                            let v = p.verts.map(|c| Vertex {
                                position: FPoint::new(left + c.at[0] * k, above + c.at[1] * k),
                                color: FColor::RGBA(
                                    c.color[0],
                                    c.color[1],
                                    c.color[2],
                                    c.color[3].min(0.996),
                                ),
                                tex_coord: FPoint::new(c.uv[0], c.uv[1]),
                            });
                            self.canvas
                                .render_geometry(&v, Some(&loaded.texture), &TRIS)?;
                        }
                    }
                    if p.clip.is_some() {
                        self.canvas.set_clip_rect(None);
                    }
                }
                Item::Glow {
                    below,
                    from,
                    to,
                    edge,
                } => {
                    let t = if *below { &mut bottom } else { &mut top };
                    t.set_blend_mode(BlendMode::Add);
                    t.set_color_mod(255, 255, 255);
                    let (all, wide) = (t.width() as f32, t.height() as f32);
                    let from = inside(t, *below, *from);
                    let to = place(*to);
                    let e = edge * k;
                    let line = |n: usize, size: f32| [0., e, size - e, size][n];
                    let mut v = Vec::new();
                    for (row, col) in (0..16).map(|n| (n / 4, n % 4)) {
                        let (x, y) = (line(col, to.w), line(row, to.h));
                        let light = [0., 1., 1., 0.];
                        v.push(Vertex {
                            position: FPoint::new(to.x + x, to.y + y),
                            color: FColor::RGBA(1., 1., 1., light[row] * light[col]),
                            tex_coord: FPoint::new(
                                (from.x + x / to.w * from.w) / all,
                                (from.y + y / to.h * from.h) / wide,
                            ),
                        });
                    }
                    let mut order: Vec<u8> = Vec::new();
                    for (row, col) in (0..9).map(|n| (n / 3, n % 3)) {
                        let at = row * 4 + col;
                        order.extend(if (row + col) % 2 == 0 && row != col {
                            [at, at + 1, at + 5, at, at + 5, at + 4]
                        } else {
                            [at, at + 1, at + 4, at + 4, at + 1, at + 5]
                        });
                    }
                    self.canvas.render_geometry(&v, Some(t), &order)?;
                }
                Item::Shade([x, y, w, h], a, b) => {
                    let corner = |x: f32, y: f32, c: &[f32; 4]| Vertex {
                        position: FPoint::new(left + x * k, above + y * k),
                        color: FColor::RGBA(c[0], c[1], c[2], c[3]),
                        tex_coord: FPoint::new(0., 0.),
                    };
                    let v = [
                        corner(*x, *y, a),
                        corner(*x, y + h, a),
                        corner(x + w, *y, b),
                        corner(x + w, y + h, b),
                    ];
                    self.canvas.render_geometry(&v, None, &QUAD)?;
                }
            }
        }
        Ok(())
    }

    /// A picture of our own over everything, with the same place and size as the game's.
    pub fn cover(&mut self, pixels: &[u8], w: u32, h: u32) -> Result<()> {
        let format = PixelFormat::try_from(SDL_PIXELFORMAT_RGBA32)?;
        let mut t = self.creator.create_texture_static(format, w, h)?;
        t.update(None, pixels, w as usize * 4)?;
        t.set_blend_mode(BlendMode::Blend);
        let (all, high) = self.canvas.output_size()?;
        let fit = layout::fit(all as f32, high as f32);
        let to = FRect::new(fit.left.round(), fit.top.round(), w as f32, h as f32);
        self.canvas.copy(&t, None, to)?;
        Ok(())
    }
}

/// A part of a screen, from 3DS pixels to those of its texture.
fn inside(t: &Texture, below: bool, [x, y, w, h]: [f32; 4]) -> FRect {
    let wide = t.width() as f32 / if below { 320. } else { 400. };
    let high = t.height() as f32 / 240.;
    FRect::new(x * wide, y * high, w * wide, h * high)
}
