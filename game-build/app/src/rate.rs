//! Pictures at the screen's rate in the events that the console shows at half of it.
//!
//! Each event says how many refreshes of the screen a picture lasts (2 in the 100 m), and the engine waits for them as
//! it shows one. Its clock is the real time between pictures, so an event goes at the same speed with one refresh each.

use crate::code::original;
use sb4_runtime::{Cpu, GuestFn};
use std::sync::atomic::{AtomicBool, Ordering};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 1] = [
    ("show_picture", hle_show_picture),
];

/// In the display object: the count of refreshes when the last picture was shown.
const LAST_SHOWN: u32 = 0x24;
/// More refreshes than any event asks for.
const LONG_AGO: u32 = 60;

static FULL: AtomicBool = AtomicBool::new(true);

pub fn set_full(full: bool) {
    FULL.store(full, Ordering::Relaxed);
}

/// Shows the picture just drawn: `(display)`. It waits until all of the picture's refreshes but one have gone by since
/// the last, and then for the next one; with the last put long ago, only for the next one.
extern "C" fn hle_show_picture(c: &mut Cpu) {
    if FULL.load(Ordering::Relaxed) {
        let last = c.r[3] + LAST_SHOWN;
        c.mem.w32(last, c.mem.r32(last).wrapping_sub(LONG_AGO));
    }
    original(0x8002_5ff8, c);
}
