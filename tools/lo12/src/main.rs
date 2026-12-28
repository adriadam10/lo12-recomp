//! Makes the library with the game's code while developing, with the compiler that is installed and its cache.
//!
//! Why: the program does it by itself for the player (`--prepare`), but with a compiler of its own and from a disc image.
//! Usage, from the repository's root: `cargo run --release -p lo12 -- build [EXTRACTED_DIR] [CODE_DIR]` (default `game`,
//! the folder that holds `sys/main.dol`, and `data/code`), or `recompile [EXTRACTED_DIR]`, which only writes the source,
//! in `game-build/code`, or `stamp`, which prints the name of the library this source makes. After CODE_DIR, `count` makes a
//! library that counts what runs (`tools/train.sh`), and `plain` one without the profile, to measure what it gives.

use lo12_code::{Result, library, profile, stamp, translate::translate};
use std::ffi::OsString;
use std::path::Path;
use wii_library::compile;

const SOURCE: &str = "game-build/code";

/// The compile cache: cargo's variable (empty, none), or sccache if it is in the path, as it may be only in cargo's own
/// configuration, which does not reach here.
fn wrapper() -> Option<OsString> {
    if let Some(wrapper) = std::env::var_os("RUSTC_WRAPPER") {
        return Some(wrapper).filter(|wrapper| !wrapper.is_empty());
    }
    let name = format!("sccache{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join(&name)).find(|path| path.is_file()).map(Into::into)
}

fn build(game: &Path, folder: &Path, how: &str) -> Result<()> {
    let library = library(folder);
    if library.exists() {
        println!("{} is up to date", library.display());
        return Ok(());
    }
    println!("{:#?}", translate(game, Path::new(SOURCE))?);
    let mut toolchain = compile::Toolchain::installed().ok_or("no Rust compiler here that can do it")?;
    toolchain.wrapper = wrapper();
    std::fs::create_dir_all(folder)?;
    toolchain.profile = match how {
        "count" => Some(compile::Profile::Count),
        "plain" => None,
        _ => Some(profile(folder)?),
    };
    // sccache counts cargo's variables in what it looks a piece up by, and `cargo run` sets them: without this, a build
    // through it finds nothing of what one without it left, all of ten minutes. (Here, as finding the compiler reads one.)
    let cargos: Vec<OsString> = std::env::vars_os().map(|(name, _)| name).filter(|name| name.to_string_lossy().starts_with("CARGO_")).collect();
    for name in cargos {
        // SAFETY: no other thread runs yet that could read them.
        unsafe { std::env::remove_var(name) };
    }
    compile::compile(&toolchain, stamp(), Path::new(SOURCE), folder, compile::jobs(), &|done| eprint!("\r{:3.0} %", done * 100.0))?;
    println!("\n{}", library.display());
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["build"] => build("game".as_ref(), "data/code".as_ref(), ""),
        ["build", game] => build(game.as_ref(), "data/code".as_ref(), ""),
        ["build", game, folder] => build(game.as_ref(), folder.as_ref(), ""),
        ["build", game, folder, how @ ("count" | "plain")] => build(game.as_ref(), folder.as_ref(), how),
        ["stamp"] => {
            println!("{}", stamp());
            Ok(())
        }
        ["recompile"] => translate("game".as_ref(), SOURCE.as_ref()).map(|stats| println!("{stats:#?}")),
        ["recompile", game] => translate(game.as_ref(), SOURCE.as_ref()).map(|stats| println!("{stats:#?}")),
        _ => Err("usage: lo12 build [EXTRACTED_DIR] [CODE_DIR] [count | plain] | recompile [EXTRACTED_DIR] | stamp".into()),
    }
}
