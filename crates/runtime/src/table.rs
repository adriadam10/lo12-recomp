//! Guest address → recompiled function lookup, used for indirect calls and jumps.

use crate::cpu::Cpu;
use crate::module::recompiled_at;
use crate::shared::shared;
use std::sync::atomic::Ordering;

/// A recompiled guest function. All arguments and results travel in the guest registers. (As C calls them: the program
/// and the game's code may come from different versions of the compiler, whose own way is not fixed.)
pub type GuestFn = extern "C" fn(&mut Cpu);

/// A recompiled function and its guest address.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    pub address: u32,
    pub run: GuestFn,
}

/// Installs the function table, from entries in any order. Call once at startup, before running guest code.
#[cfg(not(game_code))]
pub fn install_functions(list: &[Entry]) {
    let base = list.iter().map(|e| e.address).min().unwrap_or(0);
    let top = list.iter().map(|e| e.address).max().unwrap_or(0);
    let mut slots = vec![None; ((top - base) / 4 + 1) as usize];
    for entry in list {
        slots[((entry.address - base) / 4) as usize] = Some(entry.run);
    }
    let slots = slots.leak();
    let shared = shared();
    if shared.functions_len.load(Ordering::Acquire) != 0 {
        panic!("function table installed twice");
    }
    shared.functions_base.store(base, Ordering::Relaxed);
    shared.functions.store(slots.as_mut_ptr(), Ordering::Relaxed);
    shared.functions_len.store(slots.len(), Ordering::Release);
}

/// The function recompiled from the code at `addr`, of the executable or of a loaded module.
#[inline]
pub fn lookup_function(addr: u32) -> Option<GuestFn> {
    listed(addr).or_else(|| listed(recompiled_at(addr)?))
}

#[inline]
fn listed(addr: u32) -> Option<GuestFn> {
    let shared = shared();
    let len = shared.functions_len.load(Ordering::Acquire);
    let offset = addr.wrapping_sub(shared.functions_base.load(Ordering::Relaxed));
    let slot = (offset / 4) as usize;
    if offset & 3 != 0 || slot >= len {
        return None;
    }
    // SAFETY: `install_functions` left `len` slots there, which are never written again nor freed.
    unsafe { *shared.functions.load(Ordering::Relaxed).add(slot) }
}
