//! Repeatable button presses for headless tests. Record absolute input frames
//! so the generated part can be appended to the replay leading to a checkpoint.
use std::io::{self, Write};
use zakuro_core::services::hid::{InputState, PadState as Pad};

pub struct Explorer<W> {
    seed: u64,
    start: u64,
    held: Pad,
    out: W,
}

impl<W: Write> Explorer<W> {
    pub fn new(seed: u64, start: u64, out: W) -> Self {
        Self {
            seed,
            start,
            held: Pad::empty(),
            out,
        }
    }

    pub fn input(&mut self, frame: u64) -> io::Result<InputState> {
        // Favor confirm to advance dialogue. Five frames down, ten up.
        const KEYS: [Pad; 12] = [
            Pad::A,
            Pad::A,
            Pad::A,
            Pad::B,
            Pad::UP,
            Pad::DOWN,
            Pad::LEFT,
            Pad::RIGHT,
            Pad::X,
            Pad::Y,
            Pad::L,
            Pad::R,
        ];
        match (frame - self.start) % 15 {
            0 => {
                self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                self.held = KEYS[(self.seed >> 32) as usize % KEYS.len()];
            }
            5 => self.held = Pad::empty(),
            _ => {
                return Ok(InputState {
                    buttons: self.held,
                    ..Default::default()
                })
            }
        }
        writeln!(self.out, "{frame} {:x} 0 0 -1 -1", self.held.bits())?;
        Ok(InputState {
            buttons: self.held,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zakuro_core::replay::Replay;

    #[test]
    fn recording_replays_from_a_checkpoint() {
        let generate = |seed| {
            let mut explorer = Explorer::new(seed, 137, Vec::new());
            let inputs: Vec<_> = (137..537).map(|i| explorer.input(i).unwrap()).collect();
            (inputs, explorer.out)
        };
        let (inputs, bytes) = generate(0);
        assert_eq!(generate(0).1, bytes);
        assert_ne!(generate(1).1, bytes);
        let path = std::env::temp_dir().join(format!("yamanote-input-{}", std::process::id()));
        std::fs::write(&path, [b"clock 42\n".as_slice(), &bytes].concat()).unwrap();
        let mut replay = Replay::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        for (frame, expected) in (137..537).zip(inputs) {
            assert_eq!(replay.input(frame), expected);
        }
    }
}
