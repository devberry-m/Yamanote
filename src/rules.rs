//! The rules of the game that the player can change. All addresses belong to the USA cartridge that `game::verify`
//! accepts.
use crate::{
    hooks::{around, original, Guest, STATE},
    settings::{self, Id},
};
use std::sync::Mutex;
use zakuro_aot::{AotExecContext, OverrideFn};
use zakuro_core::memory::Memory;

/// Where the game's program begins in memory.
const PROGRAM: u32 = 0x10_0000;
/// The kinds of demons and people, and where in each the experience and the Macca are that it brings.
const KINDS: (u32, u32, u32) = (0x35_2ec8, 0x3c, 233);
const BRINGS: [(Id, u32); 2] = [(Id::Experience, 8), (Id::Macca, 10)];
/// What each reward costs at the start of a New Game Plus.
const REWARDS: (u32, u32, u32) = (0x35_2d24, 0x10, 13);
const SCREEN: u32 = 0x3b_5efc;
const COMPENDIUM: u8 = 47;
const NEW_GAME_PLUS: u8 = 48;
/// One byte of unused data-page padding, before the translated line in fixes.rs.
/// Store mode + 1 so a checkpoint carries the quoted price policy, even mid-prompt.
const PRICE_MODE: u32 = 0x3e_acf0;

/// The numbers in the program's tables that depend on the choices, and what was written there last.
#[derive(Default)]
pub struct Tables {
    interpret: bool,
    earnings: Option<[usize; 2]>,
    rewards: Option<bool>,
    compendium: Option<u8>,
}

impl Tables {
    pub fn new(interpret: bool) -> Self {
        Self {
            interpret,
            ..Default::default()
        }
    }

    /// Call before a frame. `code` is the program as it is on the cartridge.
    pub fn apply(&mut self, memory: &mut Memory, code: &[u8]) -> crate::Result<()> {
        restore_all(memory);
        let mut screen = [0];
        memory.read_bytes(SCREEN, &mut screen);
        // A purchase checks the price twice, and removing a reward refunds its
        // current cost. Leave both policies alone while their screen is open.
        if screen[0] == COMPENDIUM {
            if self.compendium.is_none() {
                let mut mode = [0];
                memory.read_bytes(PRICE_MODE, &mut mode);
                if !matches!(mode[0], 1..=3) {
                    return Err("Old compendium checkpoint lacks prices. Resume before entering the compendium.".into());
                }
                if self.interpret && mode[0] != 1 {
                    return Err("Discounted compendium checkpoint needs the price hook. Resume without --interpret.".into());
                }
                self.compendium = Some(mode[0]);
            }
        } else {
            // The interpreter never calls the price hook.
            let mode = if self.interpret {
                1
            } else {
                settings::get(Id::Compendium) as u8 + 1
            };
            if self.compendium != Some(mode) {
                memory.write_bytes(PRICE_MODE, &[mode]);
                self.compendium = Some(mode);
            }
        }
        let mut put =
            |(at, each, count): (u32, u32, u32), field: u32, change: &dyn Fn(u32) -> u32| {
                for at in (0..count).map(|n| at + n * each + field) {
                    let from = (at - PROGRAM) as usize;
                    let sold = u16::from_le_bytes([code[from], code[from + 1]]);
                    let ours = change(sold as u32).min(0xffff) as u16;
                    memory.write_bytes(at, &ours.to_le_bytes());
                }
            };
        let earnings = [Id::Experience, Id::Macca].map(settings::get);
        if self.earnings != Some(earnings) {
            for (id, field) in BRINGS {
                put(KINDS, field, &|n| n * halves(id) / 2);
            }
            self.earnings = Some(earnings);
        }
        let free = settings::on(Id::NewGamePlus);
        if screen[0] != NEW_GAME_PLUS && self.rewards != Some(free) {
            put(REWARDS, 0, &|n| if free { 0 } else { n });
            self.rewards = Some(free);
        }
        Ok(())
    }
}

/// How many times as much of something a fight brings, in halves.
fn halves(id: Id) -> u32 {
    [2, 3, 4, 6][settings::get(id)]
}

/// Bytes of the game that hold another value while one of its functions runs: where, the game's value and ours.
static BORROWED: Mutex<Vec<(u32, u8, u8)>> = Mutex::new(Vec::new());

/// Returns how many bytes to give back.
fn borrow(g: &Guest, at: Option<u32>, change: impl Fn(u8) -> u8) -> usize {
    let (Some(at), Ok(mut all)) = (at, BORROWED.lock()) else {
        return 0;
    };
    let Some(sold) = g.byte(at) else { return 0 };
    all.push((at, sold, change(sold)));
    g.set_byte(at, change(sold));
    1
}

fn give_back(g: &Guest, borrowed: usize) {
    let Ok(mut all) = BORROWED.lock() else { return };
    for _ in 0..borrowed {
        if let Some((at, sold, ours)) = all.pop() {
            // The function may have changed it itself.
            if g.byte(at) == Some(ours) {
                g.set_byte(at, sold);
            }
        }
    }
}

/// A function that was interrupted did not give back what it had borrowed.
fn restore_all(memory: &mut Memory) {
    if let Ok(mut all) = BORROWED.lock() {
        for (at, sold, ours) in all.drain(..).rev() {
            let mut now = [0];
            memory.read_bytes(at, &mut now);
            if now[0] == ours {
                memory.write_bytes(at, &[sold]);
            }
        }
    }
}

/// The part of the game's state that holds its flags.
fn flags(g: &Guest) -> Option<u32> {
    g.word(STATE).map(|p| p + 0x500)
}

/// The four places that ask for the difficulty: experience and Macca after a fight, those a script gives, and twice
/// how soon a team acts. The lowest bit is set on Easy.
const ASK_DIFFICULTY: [u32; 4] = [0x10_4580, 0x10_5958, 0x1d_0a28, 0x21_3b08];
fn difficulty(g: &Guest) -> usize {
    match settings::get(Id::Difficulty) {
        0 => 0,
        n => borrow(g, flags(g).map(|f| f + 0x14), |b| b & !1 | (n == 1) as u8),
    }
}

/// The seven places that compare a demon's level with the highest one you may fuse. That is the hero's, or this one
/// if it is higher.
const ASK_FUSION: [u32; 7] = [
    0x16_ee80, 0x16_f0f4, 0x18_12ac, 0x1d_ab88, 0x1f_af7c, 0x26_bd04, 0x27_4c14,
];
fn fusion_limit(g: &Guest) -> usize {
    match settings::on(Id::FusionLimit) {
        true => borrow(g, flags(g).map(|f| f + 0x2f5), |_| 99),
        false => 0,
    }
}

macro_rules! borrowing {
    ($step:expr, $places:expr, $($name:ident $n:literal)*) => {
        $(around!($name, $places[$n], $step, give_back);)*
    };
}

/// Points to the battle, which has pointers to the two teams of a fight this far in.
const BATTLE: u32 = 0x39_71d0;
const TEAMS: [u32; 2] = [0x37ec, 0x37f0];
/// Hands out experience and Macca. An enemy brings what its kind does, see `Tables`, and a few more or less of its
/// own, which have to grow by as much.
fn reward_begins(g: &Guest) -> usize {
    let mut count = difficulty(g);
    let battle = g.word(BATTLE).unwrap_or(0);
    for (id, field) in [(Id::Experience, 0x38), (Id::Macca, 0x3a)] {
        let halves = halves(id) as i32;
        for team in TEAMS.map(|at| g.word(battle + at)) {
            let Some(team) = team.filter(|t| halves != 2 && *t != 0) else {
                continue;
            };
            for at in (0..3).map(|n| team + 8 + 0xa0 * n + field) {
                let own = g.half(at).unwrap_or(0) as i16 as i32;
                let ours = (own * halves / 2).clamp(-0x8000, 0x7fff) as i16;
                for (n, byte) in ours.to_le_bytes().into_iter().enumerate() {
                    count += borrow(g, Some(at + n as u32), |_| byte);
                }
            }
        }
    }
    count
}
around!(difficulty0, ASK_DIFFICULTY[0], reward_begins, give_back);
borrowing!(difficulty, ASK_DIFFICULTY, difficulty1 1 difficulty2 2 difficulty3 3);
borrowing!(fusion_limit, ASK_FUSION, fusion0 0 fusion1 1 fusion2 2 fusion3 3 fusion4 4 fusion5 5 fusion6 6);

/// Whether a reward of New Game Plus was taken. The one that ends the loss of experience from weaker demons is asked
/// for by the function that hands out experience.
const REWARD: u32 = 0x1f_2d20;
const EXPERIENCE: std::ops::Range<u32> = 0x10_4580..0x10_536c;
fn reward_asked(g: &Guest) -> bool {
    g.reg(0) == 7 && EXPERIENCE.contains(&g.reg(14)) && settings::on(Id::WeakDemons)
}
fn reward_told(g: &Guest, yes: bool) {
    if yes {
        g.set_reg(0, 1);
    }
}
around!(reward, REWARD, reward_asked, reward_told);

/// What it costs to summon a demon from the compendium.
const PRICE: u32 = 0x1d_b528;
fn price_told(g: &Guest, _: ()) {
    match g.byte(PRICE_MODE) {
        Some(2) => g.set_reg(0, g.reg(0) / 2),
        Some(3) => g.set_reg(0, 0),
        _ => (),
    }
}
around!(price, PRICE, |_: &Guest| (), price_told);

/// The damage of an attack before resistances and skills change it: who attacks whom, two registers for the skill,
/// and on the stack a word and where to put the damage. Tells what kind of effect it is: 1 and 2 are damage.
const DAMAGE: u32 = 0x23_f994;
/// For each choice, percent of what you deal and of what you take.
const DAMAGES: [(u32, u32); 4] = [(100, 100), (130, 65), (85, 125), (70, 160)];

/// Whether somebody in battle is an enemy. Their place in the team tells where the team is.
fn enemy(g: &Guest, member: u32) -> Option<bool> {
    let place = g.byte(member + 8)? as u32;
    let team = member.checked_sub(8 + 0xa0 * place)?;
    // One bit for the player, others for allies and for two kinds of enemies.
    Some(g.byte(team + 0x1ea)? & 0xf8 != 0)
}

/// Where the damage will be, and percent of it to keep.
fn attack(g: &Guest) -> Option<(u32, u32)> {
    let (deal, take) = DAMAGES[settings::get(Id::Fights)];
    let percent = match (enemy(g, g.reg(0))?, enemy(g, g.reg(1))?) {
        (false, true) => deal,
        (true, false) => take,
        _ => 100,
    };
    (percent != 100).then_some((g.word(g.reg(13) + 4)?, percent))
}
fn attacked(g: &Guest, change: Option<(u32, u32)>) {
    let Some((at, percent)) = change else { return };
    if let (1 | 2, Some(damage)) = (g.reg(0), g.word(at)) {
        if (1..1_000_000).contains(&damage) {
            g.set_word(at, (damage * percent / 100).max(1));
        }
    }
}
around!(damage, DAMAGE, attack, attacked);

/// Copies the line-up of a battle from its file into the teams, see `fixes`. In the hard Free Battle of the 7th Day
/// one team is led by Yaksa nine times out of ten, else by Shiva, who on the DS had Victory Cry.
pub fn victory_cry(g: &Guest, battle: u32, files: u32) -> Option<()> {
    const BATTLE: u32 = 143;
    /// The third list of leaders: how often each appears, added up, and then each one's description.
    const LIST: u32 = 0xc + 4 * 2;
    const SHIVA: u16 = 61;
    const LIFE_AID: u8 = 0x34;
    const VICTORY_CRY: u8 = 0x37;
    if battle != BATTLE {
        return None;
    }
    let file = g.word(files)?;
    let list = file + g.word(file + LIST)?;
    let shiva = list + 12 + 0x94;
    if g.half(shiva + 2)? != SHIVA {
        return None;
    }
    let (skill, often) = (shiva + 0x1f, list + 4);
    let wanted = settings::on(Id::VictoryCry);
    let now = g.byte(skill)?;
    if wanted && now == LIFE_AID {
        g.set_byte(skill, VICTORY_CRY);
        g.set_byte(often, 0);
    } else if !wanted && now == VICTORY_CRY {
        g.set_byte(skill, LIFE_AID);
        g.set_byte(often, 90);
    }
    Some(())
}

pub fn hooks() -> Vec<(u32, OverrideFn)> {
    let difficulty: [OverrideFn; 4] = [difficulty0, difficulty1, difficulty2, difficulty3];
    let fusion: [OverrideFn; 7] = [
        fusion0, fusion1, fusion2, fusion3, fusion4, fusion5, fusion6,
    ];
    let mut hooks: Vec<_> = ASK_DIFFICULTY.into_iter().zip(difficulty).collect();
    hooks.extend(ASK_FUSION.into_iter().zip(fusion));
    hooks.extend([
        (REWARD, reward as OverrideFn),
        (PRICE, price as OverrideFn),
        (DAMAGE, damage as OverrideFn),
    ]);
    hooks
}

#[cfg(test)]
mod tests {
    use super::*;
    use zakuro_common::memory_map::FCRAM_PADDR;
    use zakuro_core::memory::{MemoryState, Permission};

    fn byte(memory: &mut Memory, address: u32) -> u8 {
        let mut value = [0];
        memory.read_bytes(address, &mut value);
        value[0]
    }

    #[test]
    fn changing_prices_waits_for_exit_even_across_checkpoints() {
        let _guard = settings::TEST_LOCK.lock().unwrap();
        let mut memory = Memory::new(false, 64 << 20);
        memory.map(
            PROGRAM,
            FCRAM_PADDR,
            0x300000,
            Permission::RW,
            MemoryState::Code,
        );
        let mut code = vec![0; 0x300000];
        code[(REWARDS.0 - PROGRAM) as usize] = 10;
        memory.write_bytes(SCREEN, &[COMPENDIUM]);
        assert!(Tables::default().apply(&mut memory, &code).is_err());
        memory.write_bytes(PRICE_MODE, &[3]);
        assert!(Tables::new(true).apply(&mut memory, &code).is_err());
        memory.write_bytes(SCREEN, &[0]);
        settings::choose("compendium=free").unwrap();
        Tables::new(true).apply(&mut memory, &code).unwrap();
        assert_eq!(byte(&mut memory, PRICE_MODE), 1);
        let mut tables = Tables::default();
        for (screen, address, normal, free) in [
            (COMPENDIUM, PRICE_MODE, 1, 3),
            (NEW_GAME_PLUS, REWARDS.0, 10, 0),
        ] {
            for start_free in [true, false] {
                let (before, after) = if start_free {
                    (free, normal)
                } else {
                    (normal, free)
                };
                let choose = |free| {
                    if free {
                        settings::choose("compendium=Free,new-game-plus=Free").unwrap();
                    } else {
                        settings::unmodified();
                    }
                };
                choose(start_free);
                tables.apply(&mut memory, &code).unwrap();
                memory.write_bytes(SCREEN, &[screen]);
                choose(!start_free);
                tables.apply(&mut memory, &code).unwrap();
                assert_eq!(byte(&mut memory, address), before);
                // A fresh host process sees only the checkpoint's guest memory.
                tables = Tables::default();
                tables.apply(&mut memory, &code).unwrap();
                assert_eq!(byte(&mut memory, address), before);
                memory.write_bytes(SCREEN, &[0]);
                tables.apply(&mut memory, &code).unwrap();
                assert_eq!(byte(&mut memory, address), after);
            }
        }
        assert!(memory.fault_summary().is_empty());
        settings::unmodified();
        settings::reset(settings::FIXES);
    }
}
