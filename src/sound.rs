//! Changes to the game's sound: how far the music drops while somebody speaks, and how loud each voice is.
use crate::{
    hooks::{before, original, Guest},
    settings::{self, Id},
};
use std::sync::atomic::{AtomicU32, Ordering};
use zakuro_aot::{AotExecContext, OverrideFn};

/// Sets the volume of the music, from the first floating point register.
const MUSIC: u32 = 0x1e_5420;
/// Lowers the music for a spoken line and brings it back, a little each frame. Its first and last address.
const DIP: std::ops::Range<u32> = 0x2c_800c..0x2c_811c;
/// The music's normal volume. During a line it falls to a quarter of that.
const FULL: f32 = 0.55;
/// Our volume over the game's, as of the last dip, for fades that begin during one.
static RATIO: AtomicU32 = AtomicU32::new(1f32.to_bits());

/// The volume to set, and the new ratio, for one the game asks for. `least` is what is left at the bottom of a dip.
fn music(asked: f32, dip: bool, least: f32, ratio: f32) -> (f32, f32) {
    if dip {
        let depth = ((FULL - asked) / (FULL * 0.75)).clamp(0., 1.);
        let ours = FULL * (1. - depth * (1. - least));
        (ours, if asked > 0. { ours / asked } else { 1. })
    } else if asked >= FULL {
        (asked, 1.)
    } else {
        ((asked * ratio).min(FULL), ratio)
    }
}

fn music_step(g: &Guest) {
    let ratio = f32::from_bits(RATIO.load(Ordering::Relaxed));
    let least = [0.25, 0.6, 1.][settings::get(Id::MusicDip)];
    if least == 0.25 && ratio == 1. {
        return;
    }
    let (volume, ratio) = music(g.float(), DIP.contains(&g.reg(14)), least, ratio);
    // Close to the game's own volume there is nothing to remember.
    let ratio = if (ratio - 1.).abs() < 0.001 {
        1.
    } else {
        ratio
    };
    RATIO.store(ratio.to_bits(), Ordering::Relaxed);
    g.set_float(volume);
}
before!(music_volume, MUSIC, music_step);

/// Starts a sound: the channel, where from, the volume and whether it repeats.
const START: u32 = 0x20_2628;
/// The channel that speaks.
const VOICE: u32 = 4;
/// For each channel, pointers to a description of the sound, to its data and to what is needed to decode it.
const ABOUT: u32 = 0x3d_bcb0;
const DATA: u32 = 0x3d_bd10;
const DECODE: u32 = 0x3d_bd70;

fn voice_step(g: &Guest) {
    if g.reg(0) == VOICE && settings::on(Id::Voices) {
        if let Some(loud) = speech(g).and_then(|s| loudness(&s)) {
            let volume = g.reg(2) as f32 * gain(loud);
            g.set_reg(2, volume.round().clamp(1., 255.) as u32);
        }
    }
}
before!(start, START, voice_step);

/// The line about to be spoken. It is in memory as a whole.
fn speech(g: &Guest) -> Option<Vec<i16>> {
    let (about, data, decode) = (
        g.word(ABOUT + 4 * VOICE)?,
        g.word(DATA + 4 * VOICE)?,
        g.word(DECODE + 4 * VOICE)?,
    );
    // 2 is the 3DS's own compression, and a line never takes a minute.
    let samples = g.word(about + 12)? as usize;
    if g.byte(about)? != 2 || samples > 60 * 32_000 {
        return None;
    }
    let bytes = g.bytes(data, samples.div_ceil(14) * 8)?;
    let head = g.bytes(decode, 0x26)?;
    let half = |at: usize| i16::from_le_bytes([head[at], head[at + 1]]);
    let table = std::array::from_fn(|n| half(2 * n));
    Some(decompress(
        &bytes,
        &table,
        [half(0x22), half(0x24)],
        samples,
    ))
}

/// Nintendo's DSP ADPCM: 14 samples in 8 bytes, each a step from what the two before it predict.
fn decompress(bytes: &[u8], table: &[i16; 16], last: [i16; 2], samples: usize) -> Vec<i16> {
    let mut out = Vec::with_capacity(samples + 14);
    let [mut one, mut two] = last.map(i32::from);
    for frame in bytes.as_chunks::<8>().0 {
        let scale = 1 << (frame[0] & 15);
        let pair = (frame[0] >> 4 & 7) as usize * 2;
        let (a, b) = (table[pair] as i32, table[pair + 1] as i32);
        for n in 2..16 {
            let four = (frame[n / 2] << (n % 2 * 4)) as i8 >> 4;
            let step = four as i32 * scale * 2048;
            let now = (step + 1024 + a * one + b * two) >> 11;
            (two, one) = (one, now.clamp(-32768, 32767));
            out.push(one as i16);
        }
    }
    out.truncate(samples);
    out
}

/// How loud a line is where somebody speaks, without its pauses. None if nobody does.
fn loudness(samples: &[i16]) -> Option<f32> {
    // Pieces of about a twentieth of a second.
    let power: Vec<f32> = samples
        .chunks(1024)
        .map(|c| c.iter().map(|&s| (s as f32).powi(2)).sum::<f32>() / c.len() as f32)
        .collect();
    let most = power.iter().copied().fold(0., f32::max);
    // A hundredth of the power is 20 decibels less.
    let speaks: Vec<f32> = power.into_iter().filter(|p| *p > most / 100.).collect();
    let mean = speaks.iter().sum::<f32>() / speaks.len().max(1) as f32;
    (mean > 100.).then(|| mean.sqrt())
}

/// Most of the way to the usual loudness, so that a whisper stays a little softer than a shout.
fn gain(loud: f32) -> f32 {
    // The game already speaks at the full volume of 255, so lines can only become softer. 97 of 100 are above this.
    const USUAL: f32 = 5000.;
    (USUAL / loud).powf(0.8).clamp(0.4, 2.)
}

pub fn hooks() -> Vec<(u32, OverrideFn)> {
    vec![
        (MUSIC, music_volume as OverrideFn),
        (START, start as OverrideFn),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_dips_as_far_as_chosen() {
        let low = FULL * 0.25;
        for least in [0.25, 0.6, 1.] {
            assert!((music(low, true, least, 1.).0 - FULL * least).abs() < 1e-5);
            assert!((music(FULL, true, least, 1.).0 - FULL).abs() < 1e-5);
        }
        // A fade that begins during a line goes on from where the music is, and ends in silence.
        let (at, ratio) = music(low, true, 0.6, 1.);
        assert!((music(low, false, 0.6, ratio).0 - at).abs() < 1e-5);
        assert_eq!(music(0., false, 0.6, ratio).0, 0.);
        assert_eq!(music(FULL, false, 0.6, ratio), (FULL, 1.));
    }

    #[test]
    fn loudness_ignores_pauses() {
        let tone: Vec<i16> = (0..20_480)
            .map(|n| if n % 64 < 32 { 2000 } else { -2000 })
            .collect();
        let mut gaps = vec![0; 20_480];
        gaps.extend(&tone);
        assert_eq!(loudness(&tone), Some(2000.));
        assert_eq!(loudness(&gaps), Some(2000.));
        assert_eq!(loudness(&[0; 4096]), None);
        assert!(gain(500.) > 1. && gain(20_000.) < 1.);
    }

    /// Measures every voice clip: GAME=dump/... OUT=work/voices.tsv cargo test --release every_voice -- --ignored
    #[test]
    #[ignore = "needs the game"]
    fn every_voice() {
        let title = zakuro_fs::Title::load(std::env::var("GAME").unwrap()).unwrap();
        let (fs, image) = (title.romfs.as_ref().unwrap(), title.image().data());
        let voices = fs.subdirs(&fs.root().unwrap());
        let voices = &voices.iter().find(|d| d.1.name == "voiceUS").unwrap().1;
        let mut out = String::new();
        for (_, dir) in fs.subdirs(voices) {
            for (_, file) in fs.files(&dir) {
                let from = fs.file_data_offset(&file) as usize;
                let d = &image[from..from + file.data_size as usize];
                let word = |at: usize| {
                    d.get(at..at + 4)
                        .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
                };
                if !d.starts_with(b"CWAV") || word(0x48) != 2 {
                    out += &format!("{}\t{}\t0\t0\t0\n", dir.name, file.name);
                    continue;
                }
                // The parts of the file, then of the first one: the description, the list of channels, the first.
                let (info, data) = (word(0x18) as usize, word(0x24) as usize);
                let about = info + 8;
                let list = info + 8 + 0x14;
                let channel = list + word(list + 8) as usize;
                let from = data + 8 + word(channel + 4) as usize;
                let decode = channel + word(channel + 12) as usize;
                let half = |at: usize| i16::from_le_bytes([d[at], d[at + 1]]);
                let samples = word(about + 12) as usize;
                let table = std::array::from_fn(|n| half(decode + 2 * n));
                let s = decompress(
                    &d[from..from + samples.div_ceil(14) * 8],
                    &table,
                    [half(decode + 0x22), half(decode + 0x24)],
                    samples,
                );
                let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
                let loud = loudness(&s).unwrap_or(0.);
                let name = file.name.split('.').next().unwrap();
                out += &format!("{}\t{name}\t{samples}\t{loud:.0}\t{peak}\n", dir.name);
            }
        }
        std::fs::write(std::env::var("OUT").unwrap(), out).unwrap();
    }
}
