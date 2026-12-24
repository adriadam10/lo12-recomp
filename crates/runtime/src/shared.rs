//! What the program and the game's code have in common.
//!
//! The game's code is a library the player's own machine makes (`crates/code`), and it has a copy of this crate
//! inside, with the inlined half of every instruction. What changes while the game runs must exist once: it is here,
//! in the program, and the library's copy reaches it through the pointer `attach` leaves. (Built with `--cfg
//! game_code`, this crate is the library's half; without it, the program's.)

use crate::cpu::Cpu;
use crate::module::{MOST_MODULES, Module, Name};
use crate::table::{Entry, GuestFn};
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering};

#[repr(C)]
pub struct Shared {
    /// Non-zero when some host thread wants running guest code to stop at its next poll point (interrupt pending,
    /// reschedule requested).
    pub poll_request: AtomicU32,
    /// Where the game loaded each module; 0 while it is not loaded.
    pub(crate) loaded: [AtomicU32; MOST_MODULES],
    pub(crate) modules: AtomicPtr<Module>,
    pub(crate) modules_len: AtomicUsize,
    /// The function table: a slot for each guest word from `functions_base` on.
    pub(crate) functions_base: AtomicU32,
    pub(crate) functions_len: AtomicUsize,
    pub(crate) functions: AtomicPtr<Option<GuestFn>>,
    pub(crate) hardware_read: extern "C" fn(u32, u32) -> u32,
    pub(crate) hardware_write: extern "C" fn(u32, u32, u32),
    pub(crate) time_base: extern "C" fn() -> u64,
    pub(crate) poll: extern "C" fn(&mut Cpu),
    pub(crate) idle: extern "C" fn(&mut Cpu),
    /// (number, whether it is a write, value to write or place for the one read): whether it was handled.
    pub(crate) special: extern "C" fn(&mut Cpu, u32, bool, &mut u32) -> bool,
    /// The message of a panic in the library, which has a panic hook of its own.
    pub(crate) panicked: extern "C" fn(*const u8, usize),
}

/// A function of the game that the program has in its own code (`hook` in the recompiler's configuration): the
/// library's calls to it go through here.
#[repr(C)]
pub struct Hook {
    name: Name,
    run: AtomicPtr<()>,
}

impl Hook {
    pub const fn new(name: &'static str) -> Hook {
        Hook { name: Name::new(name), run: AtomicPtr::new(std::ptr::null_mut()) }
    }

    pub fn name(&self) -> &'static str {
        self.name.get()
    }

    pub fn set(&self, run: GuestFn) {
        self.run.store(run as *mut (), Ordering::Release);
    }

    /// The library's call to the program's function. The program sets every hook before any guest code runs.
    #[inline]
    pub fn call(&self, c: &mut Cpu) {
        let run = self.run.load(Ordering::Relaxed);
        assert!(!run.is_null(), "the program did not set the hook {}", self.name());
        // SAFETY: not null, so it is the `GuestFn` that `set` stored.
        let run: GuestFn = unsafe { std::mem::transmute(run) };
        run(c)
    }
}

/// What the library hands to the program: pointers to its own tables, and their lengths.
#[repr(C)]
pub struct Code {
    pub functions: *const Entry,
    pub functions_len: usize,
    /// The translated originals of the hooked functions.
    pub originals: *const Entry,
    pub originals_len: usize,
    pub hooks: *const Hook,
    pub hooks_len: usize,
    pub modules: *const Module,
    pub modules_len: usize,
}

// SAFETY: the pointers are to the library's own statics.
unsafe impl Sync for Code {}

/// The one symbol the library exports, `lo12_code`: given the program's half, it returns the code's.
pub type Open = unsafe extern "C" fn(&'static Shared) -> &'static Code;

#[cfg(not(game_code))]
mod own {
    use super::*;
    use crate::{cpu, mem};
    use std::ptr::null_mut;

    static SHARED: Shared = Shared {
        poll_request: AtomicU32::new(0),
        loaded: [const { AtomicU32::new(0) }; MOST_MODULES],
        modules: AtomicPtr::new(null_mut()),
        modules_len: AtomicUsize::new(0),
        functions_base: AtomicU32::new(0),
        functions_len: AtomicUsize::new(0),
        functions: AtomicPtr::new(null_mut()),
        hardware_read: mem::hardware_read,
        hardware_write: mem::hardware_write,
        time_base: cpu::shared_time_base,
        poll: cpu::shared_poll,
        idle: cpu::shared_idle,
        special: cpu::shared_special,
        panicked,
    };

    #[inline(always)]
    pub fn shared() -> &'static Shared {
        &SHARED
    }

    /// A panic of the game's code goes on as one of the program's, whose hook reports it and ends the program.
    extern "C" fn panicked(text: *const u8, len: usize) {
        // SAFETY: the library's hook passes a string that lives until this returns.
        let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text, len) });
        panic!("in the game's code: {text}");
    }
}

#[cfg(game_code)]
mod own {
    use super::*;

    static SHARED: AtomicPtr<Shared> = AtomicPtr::new(std::ptr::null_mut());

    #[inline(always)]
    pub fn shared() -> &'static Shared {
        // SAFETY: `attach` ran before any of the library's code, with a reference that lives as long as the program.
        unsafe { &*SHARED.load(Ordering::Relaxed) }
    }

    pub fn attach(shared: &'static Shared) {
        SHARED.store(std::ptr::from_ref(shared).cast_mut(), Ordering::Release);
        std::panic::set_hook(Box::new(|info| {
            let text = info.to_string();
            (self::shared().panicked)(text.as_ptr(), text.len());
        }));
    }
}

pub use own::*;
