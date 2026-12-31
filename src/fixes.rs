//! Repairs of mistakes in the remake, each of which the player can switch off, see `settings`.
//! All addresses belong to the USA cartridge that `game::verify` accepts.
use crate::{
    hooks::{around, before, original, Guest, STATE},
    rules,
    settings::{on, Id},
};
use zakuro_aot::{AotExecContext, OverrideFn};
use zakuro_core::memory::Memory;

/// The game's text of Cursed Dance and ours: "caster" and "target", in the wide letters the game uses.
const CURSED_DANCE: (u32, &[u8; 12], &[u8; 12]) = (
    0x36_172b,
    b"\x82\x83\x82\x81\x82\x93\x82\x94\x82\x85\x82\x92",
    b"\x82\x94\x82\x81\x82\x92\x82\x87\x82\x85\x82\x94",
);

/// Swaps the text to what was chosen. Call before a frame.
pub fn apply(memory: &mut Memory) {
    let (at, game, ours) = CURSED_DANCE;
    let (from, to) = if on(Id::CursedDance) {
        (game, ours)
    } else {
        (ours, game)
    };
    let mut now = [0; 12];
    memory.read_bytes(at, &mut now);
    if now == *from {
        memory.write_bytes(at, to);
    }
}

/// Copies the line-up of a battle from its file into the teams. Its script is in memory by then as well.
const LINE_UP: u32 = 0x23_037c;
/// Points to a record, which has a pointer to the files of the battle at 12.
const FILES: u32 = 0x33_1a98;
fn line_up_step(g: &Guest) {
    let battle = g.word(STATE).and_then(|p| g.word(p + 0x508));
    let files = g.word(FILES + 12);
    if let (Some(battle), Some(files)) = (battle.map(|b| b & 0xffff), files) {
        if crate::hooks::BATTLE.load(std::sync::atomic::Ordering::Relaxed) != 0
            && g.word(files).is_some_and(|file| file != 0)
        {
            println!("battle_start index={battle}");
        }
        leader(g, battle, files);
        line(g, battle, files);
        rules::victory_cry(g, battle, files);
    }
}
before!(line_up, LINE_UP, line_up_step);

/// In two battles the leader of the first team has another number in the line-up than in the script, which then puts
/// a team on the map that does not exist. Midori has several numbers, one for each set of clothes, and Kaido has one
/// of his own while his COMP is flat.
fn leader(g: &Guest, battle: u32, files: u32) -> Option<()> {
    // The place of the battle in the game's list, the number in the line-up, the number in the script.
    const LEADERS: [(u32, u32, u32); 2] = [(66, 0x6, 0x13), (70, 0x4, 0x315)];
    let &(_, game, ours) = LEADERS.iter().find(|l| l.0 == battle)?;
    // The first team stands behind the number of teams.
    let file = g.word(files)?;
    let leader = file + g.word(file + 4)? + 4;
    let now = g.word(leader)?;
    let (from, to) = if on(Id::Rescue) {
        (game, ours)
    } else {
        (ours, game)
    };
    if now & 0xffff == from {
        g.set_word(leader, now & 0xffff_0000 | to);
    }
    Some(())
}

/// One line of Belberith's was never translated. English needs more room than the Japanese has, so ours goes behind
/// the program's own data, where the last page of memory is free, and the script's list of texts points there.
fn line(g: &Guest, battle: u32, files: u32) -> Option<()> {
    const FREE: u32 = 0x3e_ad00;
    const BATTLE: u32 = 69;
    const NUMBER: u32 = 91;
    /// Where the Japanese stands, counted from the list.
    const GAME: u32 = 0x812d - 0x5210;
    /// With the same marks for the voice as the original.
    const OURS: &str = "<vd=232D><vp=0001>Not bad, Bel of the human<br>world! But do not think you<br>can defeat me!";
    if battle != BATTLE {
        return None;
    }
    let file = g.word(files + 4)?;
    let list = file + g.word(file + 0x68)? + 4;
    let entry = list + 4 * NUMBER;
    let ours = FREE.wrapping_sub(list);
    let (from, to) = if on(Id::Belberith) {
        (GAME, ours)
    } else {
        (ours, GAME)
    };
    if g.word(entry)? == from {
        for (at, four) in (FREE..).step_by(4).zip(wide(OURS).chunks(4)) {
            let mut word = [0; 4];
            word[..four.len()].copy_from_slice(four);
            g.set_word(at, u32::from_le_bytes(word));
        }
        g.set_word(entry, to);
    }
    Some(())
}

/// A text as the game keeps it: wide letters in Shift-JIS, marks between < and > as they are, a zero at the end.
fn wide(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut mark = false;
    for c in text.bytes() {
        mark |= c == b'<';
        if mark {
            out.push(c);
            mark = c != b'>';
            continue;
        }
        let code: u16 = match c {
            b'0'..=b'9' => 0x824f + (c - b'0') as u16,
            b'A'..=b'Z' => 0x8260 + (c - b'A') as u16,
            b'a'..=b'z' => 0x8281 + (c - b'a') as u16,
            b',' => 0x8143,
            b'.' => 0x8144,
            b'!' => 0x8149,
            _ => 0x8140,
        };
        out.extend(code.to_be_bytes());
    }
    out.push(0);
    out
}

/// Works out what a new demon inherits, into the state of the fusion screen. The new demon's own stats are single
/// bytes at 0x4e of that, what its parents give is 0x10 further on as halves, and what a Mitama adds follows.
/// A parent whose stats were lowered gives less than nothing, and nobody stops the sum at zero.
const INHERIT: u32 = 0x27_3f80;
/// Shows one of the demons of a fusion. Its third argument is set for the new one, whose stats come from the state.
const SHOW: u32 = 0x1d_e390;
const FUSION: u32 = 0x35_27d0;

fn sane_stats(g: &Guest, state: u32) -> Option<()> {
    for n in 0..4 {
        let own = g.byte(state + 0x4e + n)? as i32;
        let given = |at: u32| g.half(state + at + 2 * n).map(|v| v as i16 as i32);
        let (parents, mitama) = (given(0x5e)?, given(0x66)?);
        if own + parents + mitama < 1 {
            g.set_half(state + 0x5e + 2 * n, (1 - own - mitama) as i16 as u16);
        }
    }
    Some(())
}
fn inherited(g: &Guest, state: u32) {
    if on(Id::FusionStats) {
        sane_stats(g, state);
    }
}
around!(inherit, INHERIT, |g: &Guest| g.reg(0), inherited);
/// Once more before it shows, in case the step above was left out.
fn show_step(g: &Guest) {
    if let (1.., Some(state)) = (g.reg(2), g.word(FUSION)) {
        inherited(g, state);
    }
}
before!(show, SHOW, show_step);

pub fn hooks() -> Vec<(u32, OverrideFn)> {
    vec![
        (LINE_UP, line_up as OverrideFn),
        (INHERIT, inherit as OverrideFn),
        (SHOW, show as OverrideFn),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_wide() {
        assert_eq!(
            wide("<br>Aa, 0!"),
            b"<br>\x82\x60\x82\x81\x81\x43\x81\x40\x82\x4f\x81\x49\0"
        );
        assert_eq!(wide("<vp=0001>a"), b"<vp=0001>\x82\x81\0");
    }
}
