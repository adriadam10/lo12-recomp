//! Guest functions replaced by native code: each `hook` of `lo12.cfg` goes to the `hle_<name>` here (code.rs), and the
//! translated original stays available (`original`). Adapted from FaceShip's `game/app/src/hooks.rs`.

use crate::code::original;
use wii_hw::report::{self, GuestArgs};
use wii_hw::sched;
use wii_runtime::{Cpu, GuestFn, clock, module_loaded, module_unloaded};
use std::sync::atomic::{AtomicU32, Ordering};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 8] = [
    ("rso_locate", hle_rso_locate),
    ("rso_locate_level", hle_rso_locate_level),
    ("rso_unlink", hle_rso_unlink),
    ("os_save_context", hle_os_save_context),
    ("os_load_context", hle_os_load_context),
    ("os_init_context", hle_os_init_context),
    ("os_report", hle_os_report),
    ("os_panic", hle_os_panic),
];

/// Where a module's header has the address and the length of its name, once the module is placed.
const MODULE_NAME: u32 = 0x10;

/// The game placed the module at `module`: from here on its code is the recompiled one.
fn module_placed(c: &Cpu, module: u32) {
    if c.r[3] == 0 {
        eprintln!("[module] the game could not place the one at {module:#010x}");
        return;
    }
    let name = c.mem.read_cstr(c.mem.r32(module + MODULE_NAME), c.mem.r32(module + MODULE_NAME + 4));
    if !module_loaded(&name, module) {
        panic!("the game loaded the module {name:?}, which was not recompiled");
    }
    eprintln!("[module] {name} loaded at {module:#010x}");
    crate::there::loaded(name.trim_end_matches(".plf"));
    crate::hold::loaded(name.trim_end_matches(".plf"));
}

extern "C" fn hle_rso_locate(c: &mut Cpu) {
    let module = c.r[3];
    original(0x8038_e760, c);
    module_placed(c, module);
}

extern "C" fn hle_rso_locate_level(c: &mut Cpu) {
    let module = c.r[3];
    original(0x8038_e770, c);
    module_placed(c, module);
}

/// The game takes a module out, after calling its epilog.
extern "C" fn hle_rso_unlink(c: &mut Cpu) {
    let module = c.r[3];
    original(0x8038_e790, c);
    if let Some(name) = module_unloaded(module) {
        eprintln!("[module] {name} unloaded");
        crate::there::unloaded(name.trim_end_matches(".plf"));
        crate::hold::unloaded(name.trim_end_matches(".plf"));
    }
}

/// Save context: run the original, then note which host thread can resume this context.
extern "C" fn hle_os_save_context(c: &mut Cpu) {
    let context = c.r[3];
    original(0x802e_0f40, c);
    sched::context_saved(context);
}

/// The code of the thread the game has for when all the others sleep: it wakes its workers, over and over, for each to look
/// whether there is something for it, and so it never sleeps itself. Its context, once it is made.
const IDLE_THREAD: u32 = 0x8003_75a8;
static IDLE: AtomicU32 = AtomicU32::new(0);
/// What a round of it takes in a test run, where time only passes when somebody waits for it, in nanoseconds.
const IDLE_ROUND: u64 = 100_000;

/// Load context: a thread switch (or the return from an interrupt handler).
extern "C" fn hle_os_load_context(c: &mut Cpu) {
    if clock::is_stepped() && c.r[3] == IDLE.load(Ordering::Relaxed) {
        clock::step_to(clock::now() + IDLE_ROUND);
        clock::taken();
    }
    sched::load_context(c);
}

/// Init context: a new thread is being set up in this block: `(context, its code, its stack)`.
extern "C" fn hle_os_init_context(c: &mut Cpu) {
    let context = c.r[3];
    if c.r[4] == IDLE_THREAD {
        IDLE.store(context, Ordering::Relaxed);
    }
    original(0x802e_1140, c);
    sched::context_initialized(context);
}

/// The game's debug print: `(format, ...)`.
extern "C" fn hle_os_report(c: &mut Cpu) {
    let text = report::format(c.mem, c.r[3], &mut GuestArgs::new(c, 4));
    eprintln!("[game] {}", text.trim_end_matches('\n'));
}

/// The game's fatal error: `(file, line, format, ...)`.
extern "C" fn hle_os_panic(c: &mut Cpu) {
    let file = c.mem.read_cstr(c.r[3], 256);
    let line = c.r[4];
    let text = report::format(c.mem, c.r[5], &mut GuestArgs::new(c, 6));
    panic!("the game reported a fatal error at {file}:{line}: {text}");
}
