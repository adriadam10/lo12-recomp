//! The versions of the game this program plays. Their executable is the same one (one byte of data apart), and so are its
//! modules between Europe and the USA, and between Japan and Korea; those two pairs differ in five modules.

use crate::Result;
use std::path::Path;

#[derive(Debug)]
pub struct Version {
    /// The game ID, the first six letters of the disc.
    pub id: &'static str,
    pub region: &'static str,
    /// The one hook in a module (`name_screen`, game-build/app/src/name.rs), where the translator puts it: in TITLE, after
    /// modules that are longer in Japan and Korea.
    pub name_screen: u32,
}

/// In TITLE, at 0xd6abc of its file, and the module at 0x7f88a000.
const WEST: u32 = 0x7f96_0abc;
/// At 0xd6aa4, and the module at 0x7f8a2000.
const EAST: u32 = 0x7f97_8aa4;

pub static VERSIONS: [Version; 4] = [
    Version { id: "SIIP8P", region: "Europe", name_screen: WEST },
    Version { id: "SIIE8P", region: "USA", name_screen: WEST },
    Version { id: "SIIJ01", region: "Japan", name_screen: EAST },
    Version { id: "SIIK01", region: "Korea", name_screen: EAST },
];

impl Version {
    /// The version of a disc with this game ID; if the program does not know it, why not.
    pub fn of(id: &str) -> Result<&'static Version> {
        VERSIONS.iter().find(|version| version.id == id).ok_or_else(|| {
            let known: Vec<String> = VERSIONS.iter().map(|version| format!("{} ({})", version.id, version.region)).collect();
            format!("it is {id}, and this program needs one of {}", known.join(", ")).into()
        })
    }

    /// The version of the extracted copy in `game` (the folder that holds `sys` and `files`).
    pub fn of_copy(game: &Path) -> Result<&'static Version> {
        let file = game.join("sys/boot.bin");
        let boot = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        Version::of(&String::from_utf8_lossy(boot.get(..6).ok_or("sys/boot.bin is too short")?))
    }

    /// Whether the library made from a copy of one is good for the other.
    pub fn same_code(&self, other: &Version) -> bool {
        self.name_screen == other.name_screen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_of_another_game_is_refused() {
        assert_eq!(Version::of("SIIE8P").unwrap().region, "USA");
        assert!(Version::of("SB4E01").unwrap_err().to_string().contains("SIIK01 (Korea)"));
    }

    #[test]
    fn the_code_is_shared_by_pairs() {
        let same = |a, b| Version::of(a).unwrap().same_code(Version::of(b).unwrap());
        assert_eq!((same("SIIP8P", "SIIE8P"), same("SIIJ01", "SIIK01"), same("SIIP8P", "SIIJ01")), (true, true, false));
    }
}
