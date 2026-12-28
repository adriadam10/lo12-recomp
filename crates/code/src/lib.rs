//! What the library with the game's code is made from: the executable and its modules, from the player's own copy, as Rust
//! source. `wii_library` compiles it, and the program opens the result (`game-build/app/src/code.rs`).

pub mod cpk;
pub mod translate;
pub mod versions;

use std::path::{Path, PathBuf};
pub use wii_library::Result;
use wii_library::{Stamp, compile::Profile};

/// Which functions of the game run in most of its events, for the compiler to put them together (`tools/train.sh`). It has
/// their names and how often each branch is taken, nothing of their code.
const PROFILE: &[u8] = include_bytes!("../game.profdata.xz");

/// The profile, left in `folder` for the compiler.
pub fn profile(folder: &Path) -> Result<Profile> {
    Profile::unpack(PROFILE, folder)
}

/// Changes with whatever the library is made from: recomp-wii's part of it, these files and the profile.
pub fn stamp() -> Stamp {
    Stamp::of(&[translate::CONFIG, include_str!("cpk.rs"), include_str!("translate.rs"), include_str!("versions.rs")]).with(PROFILE)
}

/// The library's file in the data folder's `code`, whatever the version of the game: the set-up removes that of one with
/// other code.
pub fn library(folder: &Path) -> PathBuf {
    stamp().library(folder)
}
