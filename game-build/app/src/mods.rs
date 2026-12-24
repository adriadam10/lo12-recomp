//! The player's mods: each folder in the data folder's `mods`, laid out for Riivolution, in the order of their names.
//!
//! Their files take the place of the disc's (`sb4_hw::mods`). A write into the game's own code is not applied, and said:
//! that code was translated before, and nothing here interprets it.

use sb4_dol::{Dol, SectionKind};
use sb4_hw::mods::{Memory, memory, set, write_memory};
use sb4_runtime::Mem;
use std::path::Path;

/// Turns on the mods in `folder`. Before the disc is read.
pub fn turn_on(folder: &Path) -> std::io::Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    let mut mods = std::fs::read_dir(folder)?.map(|entry| Ok(entry?.path())).collect::<std::io::Result<Vec<_>>>()?;
    mods.retain(|path| path.is_dir());
    mods.sort();
    for path in &mods {
        eprintln!("[mods] on: {}", path.display());
    }
    set(mods);
    Ok(())
}

/// Makes the mods' writes into memory, once the game's executable is there.
pub fn write(mem: Mem, dol: &Dol) {
    let in_code = |patch: &Memory| {
        !patch.search
            && dol.sections.iter().any(|s| {
                s.kind == SectionKind::Text && patch.address < s.address + dol.section_bytes(s).len() as u32 && s.address < patch.address + patch.value.len() as u32
            })
    };
    let (code, data): (Vec<Memory>, Vec<Memory>) = memory().iter().cloned().partition(in_code);
    for patch in &code {
        eprintln!("[mods] not applied: {}: it changes the game's code at {:#010x}", patch.from, patch.address);
    }
    write_memory(mem, &data);
}
