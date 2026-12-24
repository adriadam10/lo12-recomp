//! Modules: code the game loads into its heap as it runs, recompiled with the executable at an
//! address of its own (`sb4-recomp`'s `module`). The game's own linker places and patches the
//! module; from the moment it does, an address of the loaded module's code stands for the one it
//! was recompiled at. The method is wiikit's `runtime/rso.cpp` (MIT, commit a60fb59).

use crate::cpu::Cpu;
use crate::shared::shared;
use std::sync::atomic::Ordering;

/// A module as recompiled: its name in the file, where its code was put, and the file's size.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Module {
    pub name: Name,
    pub base: u32,
    pub size: u32,
}

/// A `&'static str` that keeps its layout from one version of the compiler to another.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Name {
    start: *const u8,
    len: usize,
}

// SAFETY: it is a `&'static str`, which nothing writes.
unsafe impl Send for Name {}
// SAFETY: as for `Send`.
unsafe impl Sync for Name {}

impl Name {
    pub const fn new(name: &'static str) -> Name {
        Name { start: name.as_ptr(), len: name.len() }
    }

    pub fn get(&self) -> &'static str {
        // SAFETY: made from a `&'static str` in `new`, the only way to make one.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.start, self.len)) }
    }
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get().fmt(f)
    }
}

pub const MOST_MODULES: usize = 64;

/// Installs the list of recompiled modules. Call once at startup, before running guest code.
#[cfg(not(game_code))]
pub fn install_modules(modules: &'static [Module]) {
    assert!(modules.len() <= MOST_MODULES, "{} modules, more than {MOST_MODULES}", modules.len());
    let shared = shared();
    if !shared.modules.load(Ordering::Acquire).is_null() {
        panic!("modules installed twice");
    }
    shared.modules_len.store(modules.len(), Ordering::Relaxed);
    shared.modules.store(modules.as_ptr().cast_mut(), Ordering::Release);
}

fn modules() -> &'static [Module] {
    let shared = shared();
    let modules = shared.modules.load(Ordering::Acquire);
    if modules.is_null() {
        return &[];
    }
    // SAFETY: `install_modules` left there a `'static` slice of this length.
    unsafe { std::slice::from_raw_parts(modules, shared.modules_len.load(Ordering::Relaxed)) }
}

/// The game placed the module called `name` at `address`. False if it was not recompiled.
pub fn module_loaded(name: &str, address: u32) -> bool {
    let loaded_at = &shared().loaded;
    let Some(i) = modules().iter().position(|m| m.name.get() == name) else { return false };
    // Whatever was loaded where it now lies is gone, whether or not the game said so.
    let end = address + modules()[i].size;
    for (module, loaded) in modules().iter().zip(loaded_at) {
        let at = loaded.load(Ordering::Relaxed);
        if at != 0 && at < end && address < at + module.size {
            loaded.store(0, Ordering::Relaxed);
        }
    }
    loaded_at[i].store(address, Ordering::Release);
    true
}

/// The game let go of the module at `address`: its name, if it was one.
pub fn module_unloaded(address: u32) -> Option<&'static str> {
    let loaded = &shared().loaded;
    let i = loaded.iter().position(|at| address != 0 && at.load(Ordering::Relaxed) == address)?;
    loaded[i].store(0, Ordering::Relaxed);
    Some(modules()[i].name.get())
}

/// Where the code at `address`, in a loaded module, was recompiled.
pub(crate) fn recompiled_at(address: u32) -> Option<u32> {
    modules().iter().zip(&shared().loaded).find_map(|(module, loaded)| {
        let at = loaded.load(Ordering::Acquire);
        (at != 0 && address.wrapping_sub(at) < module.size).then(|| module.base + (address - at))
    })
}

impl Cpu {
    /// The relocated 16-bit immediate, sign-extended, at `offset` of module `i` as the game loaded it.
    #[inline(always)]
    pub fn module_immediate(&self, i: usize, offset: u32) -> u32 {
        self.mem.r16(shared().loaded[i].load(Ordering::Relaxed).wrapping_add(offset)) as i16 as u32
    }

    /// An address in module `i` as loaded, turned into the one it was recompiled at.
    #[inline]
    pub fn module_address(&self, i: usize, address: u32) -> u32 {
        address.wrapping_sub(shared().loaded[i].load(Ordering::Relaxed)).wrapping_add(modules()[i].base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mem;

    static TWO: [Module; 2] = [Module { name: Name::new("A"), base: 0x7E60_0000, size: 0x1000 }, Module { name: Name::new("B"), base: 0x7E70_0000, size: 0x1000 }];

    #[test]
    fn a_loaded_modules_addresses_stand_for_the_recompiled_ones() {
        install_modules(&TWO);
        assert!(!module_loaded("C", 0x9000_0000));
        assert!(module_loaded("A", 0x9000_0000));
        assert_eq!(recompiled_at(0x9000_0010), Some(0x7E60_0010));
        assert_eq!(recompiled_at(0x9000_1000), None);
        let cpu = Cpu::new(Mem::new());
        cpu.mem.w16(0x9000_0022, 0x8001);
        assert_eq!(cpu.module_immediate(0, 0x22), 0xFFFF_8001);
        assert_eq!(cpu.module_address(0, 0x9000_0010), 0x7E60_0010);
        // Another loaded over it takes its place.
        assert!(module_loaded("B", 0x9000_0800));
        assert_eq!(recompiled_at(0x9000_0010), None);
        assert_eq!(module_unloaded(0x9000_0800), Some("B"));
        assert_eq!((recompiled_at(0x9000_0810), module_unloaded(0x9000_0800)), (None, None));
    }
}
