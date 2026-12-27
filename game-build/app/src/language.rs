//! One language: the player's choice in the settings, and the one of the game's own Options, are the same.
//!
//! The console's language only decides how the game starts, and not even that in Japan and Korea, whose discs start in
//! their own though every disc has the texts of all: here each starts in the settings'. A save has its own, and the game goes over to it as it reads
//! the save: with the settings alone, whoever had a save saw the title in the language chosen and the rest in the old one.
//! Here a save is read as if it had the settings' language, and one chosen in the game's Options goes to the settings.

use crate::code::original;
use lo12_menu::Settings;
use wii_runtime::{Cpu, GuestFn};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 3] = [
    ("start_state", hle_start_state),
    ("read_profile", hle_read_profile),
    ("set_language", hle_set_language),
];

/// The console's number for each language and the game's: Japanese, English, German, French, Spanish, Italian, Dutch, Korean.
const LANGUAGES: [(u8, u32); 8] = [(0, 0), (1, 1), (2, 4), (3, 2), (4, 5), (5, 3), (6, 6), (9, 7)];
/// In the game's state: its language.
const STATE_LANGUAGE: u32 = 0x90;
/// The kind of a save's profile that the game reads.
const PROFILE: u32 = 3;
/// In a profile as saved: its language.
const SAVED_LANGUAGE: u32 = 0x20;

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// The console's number for the language the game is in.
static LANGUAGE: AtomicU8 = AtomicU8::new(1);

/// The game starts in `language`, the console's number, and one chosen in it is written in the settings `file`.
pub fn start(language: u8, file: PathBuf) {
    LANGUAGE.store(language, Ordering::Relaxed);
    let _ = FILE.set(file);
}

fn to_game(console: u8) -> Option<u32> {
    LANGUAGES.iter().find(|(number, _)| *number == console).map(|(_, game)| *game)
}

fn to_console(game: u32) -> Option<u8> {
    LANGUAGES.iter().find(|(_, number)| *number == game).map(|(console, _)| *console)
}

/// Makes the game's state, as it starts: `(state)`, which it returns.
extern "C" fn hle_start_state(c: &mut Cpu) {
    original(0x8003_eb08, c);
    if let Some(language) = to_game(LANGUAGE.load(Ordering::Relaxed)) {
        c.mem.w32(c.r[3] + STATE_LANGUAGE, language);
    }
}

/// Takes a profile out of a save: `(kind, _, profile)`.
extern "C" fn hle_read_profile(c: &mut Cpu) {
    if c.r[3] == PROFILE && let Some(language) = to_game(LANGUAGE.load(Ordering::Relaxed)) {
        c.mem.w32(c.r[5] + SAVED_LANGUAGE, language);
    }
    original(0x8027_874c, c);
}

/// The game goes over to a language: `(state, language)`.
extern "C" fn hle_set_language(c: &mut Cpu) {
    if let Some(language) = to_console(c.r[4]) && LANGUAGE.swap(language, Ordering::Relaxed) != language {
        eprintln!("[language] the game is now in {language}, the console's number for it");
        if let Some(file) = FILE.get() && let Err(e) = Settings::write(file, "language", Settings::language_of(language).into()) {
            eprintln!("[language] {}: {e}", file.display());
        }
    }
    original(0x8003_ef74, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_goes_to_the_game_and_back() {
        for console in [0, 1, 2, 3, 4, 5, 6, 9] {
            assert_eq!(to_game(console).and_then(to_console), Some(console));
        }
        // (The console's 7 and 8 are the two kinds of Chinese.)
        assert_eq!((to_game(7), to_game(8), to_console(8)), (None, None, None));
    }
}
