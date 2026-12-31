//! A list of everything the game draws in one frame, for working out how its screens are built.
use std::{fmt::Write, sync::Mutex};
use zakuro_gpu::{registers::*, shader::*, Gpu};

static LOG: Mutex<Option<String>> = Mutex::new(None);

fn line(kind: &str, r: &[u32], vs: &ShaderUnit, vertices: &[[Vec4; 16]]) {
    let Ok(mut log) = LOG.lock() else { return };
    let Some(out) = log.as_mut() else { return };
    let (w, h) = (
        r[REG_TEXTURE0_DIMENSIONS] >> 16,
        r[REG_TEXTURE0_DIMENSIONS] & 0xffff,
    );
    let _ = write!(
        out,
        "{kind} fb={:07x} dim={:x} n={} tex={}:{:07x}:{w}x{h}:f{} blend={:08x} tev0={:08x},{:08x},{:08x},{:08x} view={:.0} u0={:?} u1={:?} u2={:?} u3={:?}",
        r[REG_COLOR_BUFFER_ADDRESS] * 8,
        r[REG_FRAMEBUFFER_DIMENSIONS],
        if vertices.is_empty() { r[REG_VERTEX_COUNT] as usize } else { vertices.len() },
        r[REG_TEXTURE_CONFIG] & 7,
        r[REG_TEXTURE0_ADDRESS] * 8,
        r[REG_TEXTURE0_FORMAT] & 15,
        r[REG_BLEND_FUNC],
        r[REG_TEV_STAGE0],
        r[REG_TEV_STAGE0 + 1],
        r[REG_TEV_STAGE0 + 2],
        r[REG_TEV_STAGE0 + 3],
        r[REG_VIEWPORT_XY],
        vs.float_uniforms[0],
        vs.float_uniforms[1],
        vs.float_uniforms[2],
        vs.float_uniforms[3],
    );
    if vertices.is_empty() {
        // GPUREG_VSH_ENTRYPOINT
        let _ = write!(out, " entry={:x} all=", r[0x2ba] & 0xffff);
        for (i, u) in vs.float_uniforms.iter().enumerate() {
            if (0..4).any(|n| u[n] != 0.) {
                let _ = write!(out, "{i}:{:.4},{:.4},{:.4},{:.4};", u[0], u[1], u[2], u[3]);
            }
        }
    }
    for v in vertices.iter().take(4) {
        let _ = write!(out, " | {:?} {:?} {:?}", v[0], v[1], v[2]);
    }
    out.push('\n');
}

fn array(r: &[u32], vs: &ShaderUnit) -> Option<[(usize, Vec4); 2]> {
    line("array", r, vs, &[]);
    crate::screens::see(r, vs)
}

fn immediate(_: f32, r: &[u32], vs: &ShaderUnit, vertices: &mut [[Vec4; 16]]) {
    line("quad", r, vs, vertices);
}

/// Start listing. The list costs time, so it is only on for the frames asked for.
pub fn begin(gpu: &mut Gpu) {
    gpu.draw_uniforms = Some(array);
    gpu.immediate_transform = Some((1., immediate));
    if let Ok(mut log) = LOG.lock() {
        *log = Some(String::new());
    }
}

pub fn end(gpu: &mut Gpu) -> String {
    crate::screens::watch(gpu);
    gpu.immediate_transform = None;
    LOG.lock()
        .ok()
        .and_then(|mut l| l.take())
        .unwrap_or_default()
}
