//! Prints calls of chosen game functions: arguments, any text they point to, and who called. For working out the game.
use crate::hooks::{original, Guest};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    OnceLock,
};
use zakuro_aot::{AotExecContext, OverrideFn};

const SLOTS: usize = 256;
/// Where the game's script interpreter goes on after a command.
const SCRIPT: u32 = 0x1f_da70;
static WATCHED: OnceLock<Vec<(u32, Option<OverrideFn>)>> = OnceLock::new();
static FRAME: AtomicU64 = AtomicU64::new(0);

pub fn frame(n: u64) {
    FRAME.store(n, Ordering::Relaxed);
}

/// Addresses on the stack that follow a call: roughly the chain of callers.
fn callers(g: &Guest) -> Vec<u32> {
    let sp = g.reg(13);
    (0..160)
        .filter_map(|i| g.word(sp + i * 4))
        .filter(|&a| {
            (0x10_0004..0x2f_2000).contains(&a)
                && g.word(a - 4).is_some_and(|w| {
                    w >> 24 & 0xf == 0xb && w >> 28 != 0xf || w & 0x0fff_fff0 == 0x012f_ff30
                })
        })
        .take(14)
        .collect()
}

unsafe fn step(ec: *mut AotExecContext, body: *const u8, slot: usize) {
    let (address, next) = WATCHED.get().expect("trace hooks installed")[slot];
    let g = Guest(ec);
    let args: Vec<_> = (0..4).map(|n| g.reg(n)).collect();
    let texts: Vec<_> = args.iter().filter_map(|&a| g.text(a)).collect();
    let frame = FRAME.load(Ordering::Relaxed);
    if g.reg(14) == SCRIPT {
        // A command of a script: the first argument points to the place in it.
        let at = g.word(args[0]).unwrap_or(0);
        let bytes: Vec<_> = (0..24).filter_map(|i| g.byte(at + i)).collect();
        println!("script frame={frame} at={at:x} {bytes:02x?}");
    } else {
        let (lr, from) = (g.reg(14), callers(&g));
        println!("call {address:x} frame={frame} r={args:x?} lr={lr:x} {texts:?} from {from:x?}");
    }
    if let Some(next) = next {
        next(ec, body);
    } else {
        original(ec, body, address);
    }
}

#[cfg(target_arch = "x86_64")]
unsafe extern "sysv64" fn hook<const N: usize>(ec: *mut AotExecContext, body: *const u8) {
    step(ec, body, N)
}
#[cfg(not(target_arch = "x86_64"))]
unsafe extern "C" fn hook<const N: usize>(ec: *mut AotExecContext, body: *const u8) {
    step(ec, body, N)
}

pub fn hooks(
    addresses: &[u32],
    mut hooks: Vec<(u32, OverrideFn)>,
) -> crate::Result<Vec<(u32, OverrideFn)>> {
    macro_rules! row {
        ($n:expr) => {
            row!($n, 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15)
        };
        ($n:expr, $($i:literal)*) => { [$(hook::<{ $n * 16 + $i }> as OverrideFn),*] };
    }
    const ALL: [[OverrideFn; 16]; SLOTS / 16] = [
        row!(0),
        row!(1),
        row!(2),
        row!(3),
        row!(4),
        row!(5),
        row!(6),
        row!(7),
        row!(8),
        row!(9),
        row!(10),
        row!(11),
        row!(12),
        row!(13),
        row!(14),
        row!(15),
    ];
    let mut list = addresses.to_vec();
    list.sort_unstable();
    list.dedup();
    if list.len() > SLOTS {
        return Err(format!("At most {SLOTS} distinct trace addresses are supported").into());
    }
    let mut watched = Vec::new();
    for (address, tracer) in list.into_iter().zip(ALL.into_iter().flatten()) {
        let next = hooks
            .iter()
            .position(|h| h.0 == address)
            .map(|i| hooks.swap_remove(i).1);
        watched.push((address, next));
        hooks.push((address, tracer));
    }
    WATCHED
        .set(watched)
        .map_err(|_| "Trace already installed")?;
    Ok(hooks)
}
