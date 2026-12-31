//! The one game this player knows, and how it starts.
use crate::{hooks, options::Options, trace, Result};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Instant};
use zakuro_core::{loader, Config, System};

pub const TITLE: u64 = 0x0004_0000_0003_8800;
const PRODUCT: &str = "CTR-P-AMTE";
const CODE: &str = "7c926b42774f3469a0f06a55f337bda680a8f6df9582af6eabcf2f906eae98a2";

/// Accept only the unmodified USA cartridge: addresses in this program belong to that build.
pub fn verify(path: &Path) -> Result<Vec<u8>> {
    let t = zakuro_fs::Title::load(path)?;
    if t.program_id() != TITLE || t.ncch.product_code != PRODUCT || t.romfs.is_none() {
        return Err(
            "Expected the decrypted USA cartridge of Devil Survivor Overclocked (CTR-P-AMTE)"
                .into(),
        );
    }
    let code = t.code()?.to_vec();
    let digest = format!("{:x}", Sha256::digest(&code));
    if digest != CODE {
        return Err(format!("Unknown code revision {digest}").into());
    }
    println!("program={TITLE:016X} product={PRODUCT} code=ok");
    Ok(code)
}

pub fn boot(o: &Options, code: &[u8], clock: Option<u64>) -> Result<System> {
    let mut s = loader::load(
        &o.game,
        Config {
            data_dir: Some(o.data.clone()),
            clock,
            resolution: o.resolution,
            hardware_renderer: true,
            texture_packs: false,
            find_recompiled: false,
            ..Default::default()
        },
    )?;
    if o.interpret {
        return Ok(s);
    }
    let t = s.title.as_ref().ok_or("The loader returned no title")?;
    let mut hooks = trace::hooks(&o.trace, hooks::all())?;
    hooks.sort_unstable_by_key(|h| h.0);
    let hooked: Vec<u32> = hooks.iter().map(|h| h.0).collect();
    let start = Instant::now();
    let image = zakuro_aot::compile_title(
        TITLE,
        &t.exheader,
        code,
        &hooked,
        &[],
        Default::default(),
        |_, _| {},
    );
    let (library, entries) = mido::bind_image(image, &hooks, Default::default(), &mut s.memory)?;
    s.recompiled = Some(library);
    println!(
        "functions={entries} compile_ms={} scale={}",
        start.elapsed().as_millis(),
        s.gpu.scale()
    );
    Ok(s)
}
