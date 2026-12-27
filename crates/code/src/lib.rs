//! What the library with the game's code is made from: the executable and its modules, from the player's own copy, as Rust
//! source. `wii_library` compiles it, and the program opens the result (`game-build/app/src/code.rs`).

pub mod cpk;
pub mod translate;
pub mod versions;

use std::path::{Path, PathBuf};
pub use wii_library::Result;
use wii_library::Stamp;

/// Changes with whatever the library is made from: recomp-wii's part of it, and these files.
pub fn stamp() -> Stamp {
    Stamp::of(&[translate::CONFIG, include_str!("cpk.rs"), include_str!("translate.rs"), include_str!("versions.rs")])
}

/// The library's file in the data folder's `code`, whatever the version of the game: the set-up removes that of one with
/// other code.
pub fn library(folder: &Path) -> PathBuf {
    stamp().library(folder)
}
