//! What is there now, by its name, for a test run to wait for it (`until TITLE`, `while GAME_RUN100M`): the modules of the
//! game's code that are loaded, by any part of their names (`until GAME_`: any event), and `name`, the name's keyboard. Its
//! scenes are in the modules, and recomp-wii's `orders` only knows the classes of the executable.

use std::sync::Mutex;

static LOADED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn modules() -> std::sync::MutexGuard<'static, Vec<String>> {
    LOADED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The game took in the module `name`, without its ending.
pub fn loaded(name: &str) {
    modules().push(name.into());
}

/// The game took the module `name` out.
pub fn unloaded(name: &str) {
    let mut modules = modules();
    if let Some(at) = modules.iter().position(|one| one == name) {
        modules.remove(at);
    }
}

/// Whether `name` is there.
pub fn is(name: &str) -> bool {
    if name == "name" { wii_input::typing::active() } else { modules().iter().any(|one| one.contains(name)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_is_there_until_it_is_taken_out() {
        loaded("TITLE");
        loaded("GAME_RUN100M");
        assert_eq!((is("TITLE"), is("GAME_"), is("GAME_FENCING")), (true, true, false));
        unloaded("GAME_RUN100M");
        assert_eq!((is("TITLE"), is("GAME_")), (true, false));
    }
}
