//! Our changes to the running game: functions of the game that call ours first.
//! All addresses belong to the USA cartridge that `game::verify` accepts.
use std::sync::atomic::{AtomicU32, Ordering};
use zakuro_aot::{AotExecContext, OverrideFn};

/// The game's memory and registers during a call.
pub struct Guest(pub *mut AotExecContext);

impl Guest {
    pub fn reg(&self, n: usize) -> u32 {
        unsafe { (*self.0).ctx.r[n] }
    }

    pub fn set_reg(&self, n: usize, value: u32) {
        unsafe { (*self.0).ctx.r[n] = value }
    }

    fn at(&self, address: u32, write: bool) -> Option<*mut u8> {
        unsafe {
            let c = &(*self.0).ctx;
            let pages = if write { c.write_pages } else { c.read_pages };
            let page = *pages.add((address >> 12) as usize);
            (!page.is_null()).then(|| page.add((address & 0xfff) as usize))
        }
    }

    pub fn byte(&self, address: u32) -> Option<u8> {
        self.at(address, false).map(|p| unsafe { *p })
    }

    pub fn word(&self, address: u32) -> Option<u32> {
        if address & 3 != 0 {
            return None;
        }
        self.at(address, false)
            .map(|p| unsafe { p.cast::<u32>().read() })
    }

    pub fn set_word(&self, address: u32, value: u32) {
        if address & 3 == 0 {
            if let Some(p) = self.at(address, true) {
                unsafe { p.cast::<u32>().write(value) }
            }
        }
    }

    pub fn half(&self, address: u32) -> Option<u16> {
        if address & 1 != 0 {
            return None;
        }
        self.at(address, false)
            .map(|p| unsafe { p.cast::<u16>().read() })
    }

    pub fn set_byte(&self, address: u32, value: u8) {
        if let Some(p) = self.at(address, true) {
            unsafe { p.write(value) }
        }
    }

    pub fn set_half(&self, address: u32, value: u16) {
        if address & 1 == 0 {
            if let Some(p) = self.at(address, true) {
                unsafe { p.cast::<u16>().write(value) }
            }
        }
    }

    /// The first floating point register, which carries the first such argument.
    pub fn float(&self) -> f32 {
        unsafe { f32::from_bits(*(*self.0).ctx.vfp) }
    }

    pub fn set_float(&self, value: f32) {
        unsafe { *(*self.0).ctx.vfp = value.to_bits() }
    }

    /// The bytes from an address on, or none if some of them do not exist.
    pub fn bytes(&self, address: u32, len: usize) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let from = address.checked_add(out.len() as u32)?;
            let here = (0x1000 - (from & 0xfff) as usize).min(len - out.len());
            let p = self.at(from, false)?;
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(p, here) });
        }
        Some(out)
    }

    /// The text at an address, when it is plain ASCII.
    pub fn text(&self, address: u32) -> Option<String> {
        let mut out = String::new();
        for a in address..address.checked_add(96)? {
            match self.byte(a)? {
                0 => break,
                c @ 32..=126 => out.push(c as char),
                _ => return None,
            }
        }
        (out.len() > 3).then_some(out)
    }
}

/// Go on with the game's own function. False if it was interrupted: the engine then goes on with it later, and what
/// was to come after it does not. That is rare, and no code that follows a call may depend on it not happening.
///
/// # Safety
/// Only from a hook, with the pointers it was given and the address it sits on.
pub unsafe fn original(ec: *mut AotExecContext, body: *const u8, address: u32) -> bool {
    let c = &mut *ec;
    c.ctx.r[15] = address;
    c.ctx.thumb = 0;
    if c.ctx.depth >= 2048 {
        c.ctx.exit = recomp_abi::EXIT_UNWIND;
        return false;
    }
    let call: OverrideFn = std::mem::transmute(c.aot_enter_ptr);
    c.ctx.depth += 1;
    call(ec, body);
    (*ec).ctx.depth -= 1;
    (*ec).ctx.exit == recomp_abi::EXIT_NONE
}

/// Makes a function the compiler can call from one that takes the guest: it runs first, then the game's own.
macro_rules! before {
    ($name:ident, $address:expr, $step:expr) => {
        #[cfg(target_arch = "x86_64")]
        unsafe extern "sysv64" fn $name(ec: *mut AotExecContext, body: *const u8) {
            $step(&Guest(ec));
            original(ec, body, $address);
        }
        #[cfg(not(target_arch = "x86_64"))]
        unsafe extern "C" fn $name(ec: *mut AotExecContext, body: *const u8) {
            $step(&Guest(ec));
            original(ec, body, $address);
        }
    };
}
pub(crate) use before;

/// The same with a step after the game's function, which gets what the first step returned.
macro_rules! around {
    ($name:ident, $address:expr, $first:expr, $then:expr) => {
        #[cfg(target_arch = "x86_64")]
        unsafe extern "sysv64" fn $name(ec: *mut AotExecContext, body: *const u8) {
            let kept = $first(&Guest(ec));
            if original(ec, body, $address) {
                $then(&Guest(ec), kept);
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        unsafe extern "C" fn $name(ec: *mut AotExecContext, body: *const u8) {
            let kept = $first(&Guest(ec));
            if original(ec, body, $address) {
                $then(&Guest(ec), kept);
            }
        }
    };
}
pub(crate) use around;

/// The opening. Its first stage starts the song (`FUN_0021213c(0, 0)` when `time == 0.0`, which sets `0x39_bb14` to 1)
/// and reads the clock twice, only going on once those readings lie at least a microsecond apart. Let the initial call
/// start the song with `time == 0.0`, then nudge `time` past zero once the stream is active.
const OPENING: u32 = 0x18_7b74;
const OPENING_SONG_ACTIVE: u32 = 0x39_bb14;
fn opening_step(g: &Guest) {
    let o = g.reg(0);
    let stage = g.word(o).map(|w| w & 0xffff);
    if stage == Some(1) && g.word(o + 4) == Some(0) && g.word(OPENING_SONG_ACTIVE) != Some(0) {
        g.set_word(o + 4, 1.6e-7f32.to_bits());
    }
}
before!(opening, OPENING, opening_step);

/// The party's portraits on the map. The game copies each one as a single run into the rows of a bigger sheet. When
/// the lines of the two sides differ in length, the engine goes on by a whole source line after every short piece and
/// loses the rest of it. A source without gaps can as well be read in lines as long as the sheet's: same bytes, same
/// places.
const COPY: u32 = 0x2b_1b14;
fn copy_step(g: &Guest) {
    let (line, gap) = (g.reg(1), g.reg(2));
    let Some(out) = g.word(g.reg(13)) else { return };
    if gap == 0 && out > 0 && line > out && line % out == 0 {
        g.set_reg(1, out);
    }
}
before!(copy, COPY, copy_step);

/// For tests: the battle to load instead of the next one, as its place in the game's list plus one.
pub static BATTLE: AtomicU32 = AtomicU32::new(0);
/// Loads the files of an event, or with 2 those of a battle.
const LOADER: u32 = 0x20_4630;
/// Where the game keeps the pointer to its state. The day, the time and the next battle are in there.
pub const STATE: u32 = 0x35_7d20;
fn loader_step(g: &Guest) {
    let battle = BATTLE.load(Ordering::Relaxed);
    if battle > 0 && g.reg(0) == 2 {
        let Some(at) = g.word(STATE).map(|p| p + 0x508) else {
            return;
        };
        let rest = g.word(at).unwrap_or(0) & 0xffff_0000;
        g.set_word(at, rest | (battle - 1));
    }
}
before!(loader, LOADER, loader_step);

/// Every hook that is always on, and those a test asked for.
pub fn all() -> Vec<(u32, OverrideFn)> {
    let mut hooks = vec![(OPENING, opening as OverrideFn), (COPY, copy as OverrideFn)];
    hooks.extend(crate::fixes::hooks());
    hooks.extend(crate::rules::hooks());
    hooks.extend(crate::sound::hooks());
    if BATTLE.load(Ordering::Relaxed) > 0 {
        hooks.push((LOADER, loader as OverrideFn));
    }
    hooks
}
