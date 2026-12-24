//! The game's executable and its modules, from the player's extracted copy, as Rust source.

use crate::{GAME_ID, Result, cpk};
use sb4_recomp::{Analysis, Config, GenStats, RegionMap};
use std::path::Path;

const CONFIG: &str = include_str!("../../../game-build/lo12.cfg");
/// The game's package with its code modules, in its folder `rso`, and the list of them that its linker reads.
const PACKAGE: &str = "files/William.cpk";
const MODULES: &str = "rso";
const LIST: &str = "William.sel";
/// How many crates the code is split into, to compile in parallel within the machine's memory.
pub const PARTS: usize = 320;

/// Translates the game in `game` (the folder that holds `sys` and `files`) into source files in `out`.
pub fn translate(game: &Path, out: &Path) -> Result<GenStats> {
    let read = |name: &str| std::fs::read(game.join(name)).map_err(|e| format!("{}: {e}", game.join(name).display()));
    let boot = read("sys/boot.bin")?;
    let id = String::from_utf8_lossy(boot.get(..6).ok_or("sys/boot.bin is too short")?).into_owned();
    if id != GAME_ID {
        return Err(format!("this copy is {id}; only {GAME_ID} (Europe) is supported").into());
    }
    let mut dol = sb4_dol::Dol::parse(read("sys/main.dol")?)?;
    let mut files = cpk::folder(&game.join(PACKAGE), MODULES)?;
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let list = files.iter().position(|f| f.name == LIST).ok_or_else(|| format!("{PACKAGE} has no {MODULES}/{LIST}"))?;
    let list = files.remove(list).data;
    let modules: Vec<Vec<u8>> = files.into_iter().filter(|f| f.name.ends_with(".rso")).map(|f| f.data).collect();
    let modules = sb4_recomp::module::link(&mut dol, &list, &modules)?;

    let config = Config::parse(CONFIG)?;
    // One version of the game, so every address stands for itself.
    let region = RegionMap::parse(&format!("game {GAME_ID}\nrange 7e000000 81800000 0"))?;
    let entries: Vec<u32> = config.entries.iter().chain(modules.iter().flat_map(|m| &m.entries)).copied().collect();
    let analysis = Analysis::run_with(&dol, &entries);
    for addr in config.hooks.keys().chain(&config.noreturn) {
        if !analysis.entries.contains_key(addr) {
            return Err(format!("lo12.cfg: {addr:#010x} is not a function entry").into());
        }
    }
    std::fs::create_dir_all(out)?;
    let options = sb4_recomp::Options { parts: PARTS, config, region, modules };
    Ok(sb4_recomp::generate(&analysis, out, &options)?)
}
