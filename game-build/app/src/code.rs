//! The library with the game's code (`crates/code`): opens it and puts the two halves together.

use lo12_code::versions::Version;
use sb4_runtime::shared::{Open, shared};
use sb4_runtime::{Cpu, Entry, GuestFn, install_functions, install_modules};
use std::path::Path;
use std::sync::OnceLock;

/// What replaces the game's functions: each `hook NAME` of `lo12.cfg`, and `name_screen`.
const HOOKS: [&[(&str, GuestFn)]; 6] =
    [&crate::hooks::HOOKS, &crate::remote::HOOKS, &crate::speaker::HOOKS, &crate::rate::HOOKS, &crate::name::HOOKS, &crate::language::HOOKS];

static ORIGINALS: OnceLock<&'static [Entry]> = OnceLock::new();

/// Loads the library, for as long as the program runs, to play a copy of this `version` of the game.
pub fn load(folder: &Path, version: &Version) -> Result<(), String> {
    let file = lo12_code::library(folder);
    if !file.exists() {
        return Err(format!("{} is not there: the game has to be prepared for this version of the program", file.display()));
    }
    // (Windows looks for a relative path in other folders.)
    let file = file.canonicalize().map_err(|e| format!("{}: {e}", file.display()))?;
    // SAFETY: the library is the one this version of the program makes (its name says so), whose entry is an `Open`;
    // it is never unloaded, and its tables are as long as it says.
    let (functions, originals, hooks, modules) = unsafe {
        let library = libloading::Library::new(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let open: Open = *library.get(b"lo12_code\0").map_err(|e| format!("{}: {e}", file.display()))?;
        std::mem::forget(library);
        let code = open(shared());
        (
            std::slice::from_raw_parts(code.functions, code.functions_len),
            std::slice::from_raw_parts(code.originals, code.originals_len),
            std::slice::from_raw_parts(code.hooks, code.hooks_len),
            std::slice::from_raw_parts(code.modules, code.modules_len),
        )
    };
    if !originals.iter().any(|entry| entry.address == version.name_screen) {
        return Err(format!("{} is not the code of this copy, {} ({}): the game has to be prepared again", file.display(), version.id, version.region));
    }
    for hook in hooks {
        let (_, run) = HOOKS.iter().copied().flatten().find(|(name, _)| *name == hook.name()).ok_or_else(|| format!("no function for the hook {}", hook.name()))?;
        hook.set(*run);
    }
    let _ = ORIGINALS.set(originals);
    install_functions(functions);
    install_modules(modules);
    Ok(())
}

/// Runs the translated original of a hooked function.
pub fn original(address: u32, c: &mut Cpu) {
    let originals = ORIGINALS.get().copied().unwrap_or_default();
    match originals.iter().find(|entry| entry.address == address) {
        Some(entry) => (entry.run)(c),
        None => panic!("the function at {address:#010x} is not hooked"),
    }
}
