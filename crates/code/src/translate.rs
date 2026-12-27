//! The game's executable and its modules, from the player's extracted copy, as Rust source.

use crate::versions::Version;
use crate::{Result, cpk};
use wii_recomp::{Analysis, Config, GenStats, RegionMap};
use std::path::Path;

pub(crate) const CONFIG: &str = include_str!("../../../game-build/lo12.cfg");
/// The game's package with its code modules, in its folder `rso`, and the list of them that its linker reads.
const PACKAGE: &str = "files/William.cpk";
const MODULES: &str = "rso";
const LIST: &str = "William.sel";
/// How many crates the code is split into, to compile in parallel within the machine's memory.
pub const PARTS: usize = 320;

/// Translates the game in `game` (the folder that holds `sys` and `files`) into source files in `out`.
pub fn translate(game: &Path, out: &Path) -> Result<GenStats> {
    let read = |name: &str| std::fs::read(game.join(name)).map_err(|e| format!("{}: {e}", game.join(name).display()));
    let version = Version::of_copy(game)?;
    let mut dol = wii_dol::Dol::parse(read("sys/main.dol")?)?;
    let mut files = cpk::folder(&game.join(PACKAGE), MODULES)?;
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let list = files.iter().position(|f| f.name == LIST).ok_or_else(|| format!("{PACKAGE} has no {MODULES}/{LIST}"))?;
    let list = files.remove(list).data;
    let modules: Vec<Vec<u8>> = files.into_iter().filter(|f| f.name.ends_with(".rso")).map(|f| f.data).collect();
    let modules = wii_recomp::module::link(&mut dol, &list, &modules)?;

    let mut config = Config::parse(CONFIG)?;
    config.hooks.insert(version.name_screen, "name_screen".into());
    // The executable is the same in every version of the game, so every address stands for itself.
    let region = RegionMap::parse(&format!("game {}\nrange 7e000000 81800000 0", version.id))?;
    let entries: Vec<u32> = config.entries.iter().chain(modules.iter().flat_map(|m| &m.entries)).copied().collect();
    let analysis = Analysis::run_with(&dol, &entries);
    for addr in config.hooks.keys().chain(&config.noreturn) {
        if !analysis.entries.contains_key(addr) {
            return Err(format!("lo12.cfg: {addr:#010x} is not a function entry").into());
        }
    }
    std::fs::create_dir_all(out)?;
    let options = wii_recomp::Options { parts: PARTS, config, region, modules };
    Ok(wii_recomp::generate(&analysis, out, &options)?)
}
