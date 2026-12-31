//! Extracts 2D quads drawn on the 3DS bottom screen so widescreen layouts can recompose backgrounds,
//! character portraits, chrome bars, and dialogue windows cleanly without 4:3 pillarboxes.
use zakuro_core::System;
use zakuro_gpu::{registers::*, shader::*};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sheet {
    pub address: u32,
    pub size: (u32, u32),
    pub format: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Texture RGBA modulated by vertex RGBA.
    Picture,
    /// Vertex RGB shaped by texture alpha (`A8` font glyphs).
    Text,
    /// Untextured solid or gradient quad.
    Solid,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Corner {
    pub at: [f32; 2],
    pub color: [f32; 4],
    pub uv: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub sheet: Sheet,
    pub style: Style,
    /// Optional upright scissor rectangle `[left, top, right, bottom]` in `320x240` bottom-screen pixels.
    pub clip: Option<[f32; 4]>,
    /// Two triangles (`6` vertices) in 3DS upright bottom-screen pixels (`320x240`).
    pub verts: [Corner; 6],
}

#[derive(Clone, Copy, Debug)]
pub struct RectQuad {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Piece {
    /// Bounding rectangle `[left, top, right, bottom]`.
    pub fn bounds(&self) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for c in &self.verts {
            b[0] = b[0].min(c.at[0]);
            b[1] = b[1].min(c.at[1]);
            b[2] = b[2].max(c.at[0]);
            b[3] = b[3].max(c.at[1]);
        }
        b
    }

    /// UV bounding rectangle `[u_min, v_min, u_max, v_max]`.
    pub fn uv_bounds(&self) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for c in &self.verts {
            b[0] = b[0].min(c.uv[0]);
            b[1] = b[1].min(c.uv[1]);
            b[2] = b[2].max(c.uv[0]);
            b[3] = b[3].max(c.uv[1]);
        }
        b
    }

    /// Returns an exact axis-aligned rectangle representation when the quad is unrotated and uniformly colored.
    pub fn as_rect(&self) -> Option<RectQuad> {
        let [x0, y0, x1, y1] = self.bounds();
        if x1 - x0 < 0.01 || y1 - y0 < 0.01 {
            return None;
        }
        let color = self.verts[0].color;
        let mut u_left: Option<f32> = None;
        let mut u_right: Option<f32> = None;
        let mut v_top: Option<f32> = None;
        let mut v_bot: Option<f32> = None;
        for c in &self.verts {
            if (0..4).any(|i| (c.color[i] - color[i]).abs() > 2e-3) {
                return None;
            }
            let on_l = (c.at[0] - x0).abs() < 0.05;
            let on_r = (c.at[0] - x1).abs() < 0.05;
            let on_t = (c.at[1] - y0).abs() < 0.05;
            let on_b = (c.at[1] - y1).abs() < 0.05;
            if !(on_l || on_r) || !(on_t || on_b) {
                return None;
            }
            let slot_u = if on_l { &mut u_left } else { &mut u_right };
            if let Some(prev) = *slot_u {
                if (prev - c.uv[0]).abs() > 2e-3 {
                    return None;
                }
            } else {
                *slot_u = Some(c.uv[0]);
            }
            let slot_v = if on_t { &mut v_top } else { &mut v_bot };
            if let Some(prev) = *slot_v {
                if (prev - c.uv[1]).abs() > 2e-3 {
                    return None;
                }
            } else {
                *slot_v = Some(c.uv[1]);
            }
        }
        let (ul, ur, vt, vb) = (u_left?, u_right?, v_top?, v_bot?);
        let (u0, u1) = (ul.min(ur), ul.max(ur));
        let (v0, v1) = (vt.min(vb), vt.max(vb));
        Some(RectQuad {
            rect: [x0, y0, x1 - x0, y1 - y0],
            uv: [u0, v0, u1 - u0, v1 - v0],
            color,
            flip_x: ul > ur,
            flip_y: vt > vb,
        })
    }

    pub fn shift(&self, dx: f32, dy: f32) -> Self {
        self.scale(1., 1., dx, dy)
    }

    pub fn scale(&self, sx: f32, sy: f32, dx: f32, dy: f32) -> Self {
        let mut out = *self;
        for c in &mut out.verts {
            c.at = [c.at[0] * sx + dx, c.at[1] * sy + dy];
        }
        if let Some([l, t, r, b]) = out.clip {
            out.clip = Some([l * sx + dx, t * sy + dy, r * sx + dx, b * sy + dy]);
        }
        out
    }
}

#[derive(Clone, Copy)]
struct LoaderRaw {
    offset: u32,
    components: u64,
    stride: u32,
    count: u32,
}

#[derive(Clone)]
pub struct Draw2D {
    pub sheet: Sheet,
    pub style: Style,
    pub clip: Option<[f32; 4]>,
    base: u32,
    first: u32,
    count: u32,
    indexed: bool,
    index_array: u32,
    format: u64,
    input_count: usize,
    input_map: u64,
    output_mask: u32,
    output_total: usize,
    output_map: [u32; 7],
    loaders: [LoaderRaw; REG_ATTRIBUTE_LOADER_COUNT],
}

pub enum BottomKind {
    Quad(Box<Draw2D>),
    Scene3D,
    Other,
}

pub fn inspect_bottom(r: &[u32], vs: &ShaderUnit) -> BottomKind {
    let entry = r[0x2ba] & 0xffff;
    let textured = r[REG_TEXTURE_CONFIG] & 1 != 0;
    // 3D map geometry uses `entry=0` with perspective projection in `u3..u5`.
    if entry == 0 && (r[REG_TEXTURE_CONFIG] & 7 != 0 || vs.float_uniforms[3][0] != 0.) {
        return BottomKind::Scene3D;
    }
    if !matches!(entry, 0 | 4 | 8) {
        return BottomKind::Other;
    }
    let count = r[REG_VERTEX_COUNT];
    let topology = (r[REG_PRIMITIVE_CONFIG] >> 8) & 3;
    if count == 0 || count > 4096 || !count.is_multiple_of(6) || !matches!(topology, 0 | 3) {
        return BottomKind::Other;
    }
    let (sheet, style) = if !textured {
        (Sheet::default(), Style::Solid)
    } else {
        let size = r[REG_TEXTURE0_DIMENSIONS];
        let sheet = Sheet {
            address: r[REG_TEXTURE0_ADDRESS] * 8,
            size: (size >> 16, size & 0xffff),
            format: r[REG_TEXTURE0_FORMAT] & 15,
        };
        let style = match r[REG_TEV_STAGE0] {
            0x0f30_0e00 | 0x0e03_0e00 => Style::Text,
            _ => Style::Picture,
        };
        (sheet, style)
    };
    let clip = (r[REG_SCISSOR_TEST] & 3 == 3).then(|| {
        let (from, to) = (r[REG_SCISSOR_START], r[REG_SCISSOR_END]);
        let bx0 = (from & 0x3ff) as f32;
        let by0 = ((from >> 16) & 0x3ff) as f32;
        let bx1 = ((to & 0x3ff) + 1) as f32;
        let by1 = (((to >> 16) & 0x3ff) + 1) as f32;
        [
            (320. - by1).clamp(0., 320.),
            (240. - bx1).clamp(0., 240.),
            (320. - by0).clamp(0., 320.),
            (240. - bx0).clamp(0., 240.),
        ]
    });
    let loaders = std::array::from_fn(|i| {
        let b = REG_ATTRIBUTE_LOADER + i * REG_ATTRIBUTE_LOADER_STRIDE;
        LoaderRaw {
            offset: r[b] & 0x0fff_ffff,
            components: r[b + 1] as u64 | (((r[b + 2] & 0xffff) as u64) << 32),
            stride: (r[b + 2] >> 16) & 0xff,
            count: (r[b + 2] >> 28) & 0xf,
        }
    });
    let output_total = (r[REG_SHADER_OUTPUT_TOTAL] & 7).min(7) as usize;
    let mut output_map = [0; 7];
    output_map[..output_total]
        .copy_from_slice(&r[REG_SHADER_OUTPUT_MAP..REG_SHADER_OUTPUT_MAP + output_total]);
    BottomKind::Quad(Box::new(Draw2D {
        sheet,
        style,
        clip,
        base: (r[REG_ATTRIBUTE_BASE] & 0x0fff_ffff) << 3,
        first: r[REG_VERTEX_OFFSET],
        count,
        indexed: r[REG_DRAW_ELEMENTS] != 0,
        index_array: r[REG_INDEX_ARRAY],
        format: r[REG_ATTRIBUTE_FORMAT_LOW] as u64 | ((r[REG_ATTRIBUTE_FORMAT_HIGH] as u64) << 32),
        input_count: (((r[REG_VS_NUM_INPUT_ATTRIBUTES] & 0xf) + 1) as usize).min(12),
        input_map: r[REG_VS_BLOCK + SHADER_INPUT_MAP_LOW] as u64
            | ((r[REG_VS_BLOCK + SHADER_INPUT_MAP_HIGH] as u64) << 32),
        output_mask: r[REG_VS_OUTPUT_MASK] & 0xffff,
        output_total,
        output_map,
        loaders,
    }))
}

fn read_component(bytes: &[u8], ty: u32) -> f32 {
    match ty {
        0 => bytes[0] as i8 as f32,
        1 => bytes[0] as f32,
        2 => i16::from_le_bytes([bytes[0], bytes[1]]) as f32,
        _ => f32::from_bits(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
    }
}

pub fn decode(s: &mut System, draws: &[Draw2D]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut buf = Vec::new();
    for d in draws {
        let indices: Vec<u32> = if d.indexed {
            let short = d.index_array & 0x8000_0000 != 0;
            let idx_size = if short { 2 } else { 1 };
            let idx_addr = d.base + (d.index_array & 0x0fff_ffff);
            let idx_len = d.count as usize * idx_size;
            buf.resize(idx_len, 0);
            if (0x1800_0000..0x1860_0000).contains(&idx_addr) {
                s.sync_gpu(idx_addr + 0x0700_0000, idx_len as u32);
            }
            if !s.memory.read_physical(idx_addr, &mut buf) {
                continue;
            }
            if short {
                buf.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_le_bytes(*b) as u32)
                    .collect()
            } else {
                buf.iter().map(|&b| b as u32).collect()
            }
        } else {
            (0..d.count).map(|i| d.first + i).collect()
        };
        let (Some(&low), Some(&high)) = (indices.iter().min(), indices.iter().max()) else {
            continue;
        };
        if high - low > 16_384 {
            continue;
        }
        let span = (high - low + 1) as usize;

        let mut reg_for_attr = [None; 12];
        for (id, slot) in reg_for_attr.iter_mut().enumerate().take(d.input_count) {
            *slot = Some(((d.input_map >> (id * 4)) & 0xf) as usize);
        }
        let mut unique_regs = vec![[[0., 0., 0., 1.]; 16]; span];
        let mut ok = true;
        for loader in d.loaders.iter().filter(|l| l.count > 0 && l.stride > 0) {
            let mut offset = 0u32;
            let mut fields = Vec::new();
            for slot in 0..loader.count.min(12) {
                let id = ((loader.components >> (slot * 4)) & 0xf) as usize;
                if id >= 12 {
                    offset = offset.next_multiple_of(4) + (id as u32 - 11) * 4;
                    continue;
                }
                let nibble = ((d.format >> (id * 4)) & 0xf) as u32;
                let (ty, cnt) = (nibble & 3, (nibble >> 2) + 1);
                let size = match ty {
                    0 | 1 => 1,
                    2 => 2,
                    _ => 4,
                };
                offset = offset.next_multiple_of(size);
                if let Some(reg) = reg_for_attr[id] {
                    fields.push((offset as usize, ty, cnt as usize, reg));
                }
                offset += size * cnt;
            }
            if fields.is_empty() {
                continue;
            }
            let addr = d.base + loader.offset + low * loader.stride;
            let total_bytes = ((high - low) * loader.stride + offset.max(loader.stride)) as usize;
            buf.resize(total_bytes, 0);
            if (0x1800_0000..0x1860_0000).contains(&addr) {
                s.sync_gpu(addr + 0x0700_0000, total_bytes as u32);
            }
            if !s.memory.read_physical(addr, &mut buf) {
                ok = false;
                break;
            }
            let stride = loader.stride as usize;
            for (vi, regs) in unique_regs.iter_mut().enumerate() {
                let vbytes = &buf[vi * stride..];
                for &(foff, ty, cnt, reg) in &fields {
                    let mut val = [0., 0., 0., 1.];
                    let step = match ty {
                        0 | 1 => 1,
                        2 => 2,
                        _ => 4,
                    };
                    for (c, slot) in val.iter_mut().enumerate().take(cnt) {
                        *slot = read_component(&vbytes[foff + c * step..], ty);
                    }
                    regs[reg] = val;
                }
            }
        }
        if !ok {
            continue;
        }
        // Map enabled output registers (`o0 <- v0, o1 <- v1, o2 <- v2`) to position, color, and UV.
        let mut enabled = [0usize; 16];
        let mut n_enabled = 0usize;
        for r_idx in 0..16 {
            if d.output_mask == 0 || (d.output_mask & (1 << r_idx)) != 0 {
                enabled[n_enabled] = r_idx;
                n_enabled += 1;
            }
        }
        let mut pos_map = [(0usize, 0usize), (0, 1), (0, 2), (0, 3)];
        let mut col_map: [Option<(usize, usize)>; 4] = [None; 4];
        let mut uv_map: [Option<(usize, usize)>; 2] = [None; 2];
        for (&reg, &word) in enabled
            .iter()
            .zip(d.output_map.iter())
            .take(d.output_total.min(n_enabled))
        {
            for comp in 0..4 {
                let sem = ((word >> (comp * 8)) & 0x1f) as usize;
                match sem {
                    0..=3 => pos_map[sem] = (reg, comp),
                    8..=11 => col_map[sem - 8] = Some((reg, comp)),
                    12..=13 => uv_map[sem - 12] = Some((reg, comp)),
                    _ => (),
                }
            }
        }
        for quad in indices.as_chunks::<6>().0 {
            let mut verts = [Corner::default(); 6];
            let mut valid = true;
            for (dst, &vi) in verts.iter_mut().zip(quad) {
                let regs = &unique_regs[(vi - low) as usize];
                let clip: [f32; 4] = std::array::from_fn(|i| regs[pos_map[i].0][pos_map[i].1]);
                if clip[3].abs() < 1e-6 {
                    valid = false;
                    break;
                }
                let inv_w = 1. / clip[3];
                let ndc_x = clip[0] * inv_w;
                let ndc_y = clip[1] * inv_w;
                let color = std::array::from_fn(|i| {
                    col_map[i].map_or(1., |(r, c)| regs[r][c]).clamp(0., 1.)
                });
                let uv = std::array::from_fn(|i| uv_map[i].map_or(0., |(r, c)| regs[r][c]));
                *dst = Corner {
                    at: [(1. - ndc_y) * 160., (1. - ndc_x) * 120.],
                    color,
                    uv,
                };
            }
            if valid {
                out.push(Piece {
                    sheet: d.sheet,
                    style: d.style,
                    clip: d.clip,
                    verts,
                });
            }
        }
    }
    out
}
