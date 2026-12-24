//! One language: the player's choice in the settings, and the one of the game's own Options, are the same.
//!
//! The console's language only decides how the game starts. A save has its own, and the game goes over to it as it reads
//! the save: with the settings alone, whoever had a save saw the title in the language chosen and the rest in the old one.
//! Here a save is read as if it had the settings' language, and one chosen in the game's Options goes to the settings.

use crate::code::original;
use lo12_menu::Settings;
use sb4_runtime::{Cpu, GuestFn};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 2] = [
    ("read_profile", hle_read_profile),
    ("set_language", hle_set_language),
];

/// The game's number for each of the console's languages: Japanese, English, German, French, Spanish, Italian, Dutch.
const GAMES: [u32; 7] = [0, 1, 4, 2, 5, 3, 6];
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
    GAMES.get(usize::from(console)).copied()
}

fn to_console(game: u32) -> Option<u8> {
    GAMES.iter().position(|&g| g == game).map(|i| i as u8)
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
        for console in 0..=6 {
            assert_eq!(to_game(console).and_then(to_console), Some(console));
        }
        assert_eq!((to_game(7), to_console(7)), (None, None));
    }
}
