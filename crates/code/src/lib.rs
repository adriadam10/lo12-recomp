//! Makes the library with the game's code, on the player's machine and from their own copy: translates the executable
//! and its modules to Rust, compiles that and links it. The program loads the result (`game-build/app/src/code.rs`).

pub mod compile;
pub mod cpk;
pub mod toolchain;
pub mod translate;
pub mod versions;

use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Changes with whatever the library is made from (build.rs).
pub const STAMP: &str = env!("STAMP");

/// The library's file in the data folder's `code`, whatever the version of the game: the set-up removes that of one with
/// other code. The same name on every system: neither minds the ending.
pub fn library(folder: &Path) -> PathBuf {
    folder.join(format!("{STAMP}.code"))
}
