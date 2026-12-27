//! The player's name, typed on the computer's keyboard into the game's own on-screen keyboard.
//!
//! The name screen is in the module TITLE, and its keyboard is Nintendo's own library, linked into it. Each frame the
//! screen has its turn, with the pointer and the buttons for the keyboard; after it, what was typed goes in here by the
//! same calls the on-screen keys, OK and B make: a letter and Backspace are commands of the keyboard's text, and the
//! screen itself has what OK and leaving do. (The keyboard's queue of letters, KPR, is no way in: a key fills and
//! empties it at once, and nothing looks at it between keys.)
//!
//! `wii_input::typing` has what was typed, and keeps the keys from being buttons meanwhile.

use crate::code::original;
use wii_input::typing::{self, Typed};
use wii_runtime::{Cpu, GuestFn};
use std::sync::atomic::{AtomicU32, Ordering};

/// The place of the hook in the version of the game that is played.
static AT: AtomicU32 = AtomicU32::new(0);

pub fn set_place(address: u32) {
    AT.store(address, Ordering::Relaxed);
}

/// What `crates/code/src/versions.rs` hooks.
pub const HOOKS: [(&str, GuestFn); 1] = [
    ("name_screen", hle_name_screen),
];

/// The name screen's fields: its keyboard while it is up, whether OK or leaving was chosen already, and what the
/// keyboard's OK and B call, an object of its own.
const KEYBOARD: u32 = 0x1C;
const ACCEPTED: u32 = 0x0C;
const LEFT: u32 = 0x0D;
const HANDLER: u32 = 0x20;
/// Methods, as places in the object's table: the handler's,
const ON_OK: u32 = 0x18;
const ON_LEAVE: u32 = 0x1C;
/// the keyboard's (its text, and the small window that can be over it),
const TEXT: u32 = 0x68;
const POPUP: u32 = 0x84;
/// that window's (what B does in it, and what B does while it is away: whether it did something),
const POPUP_BACK: u32 = 0x4C;
const POPUP_AWAY_BACK: u32 = 0xDC;
/// (its field: whether it is there)
const POPUP_UP: u32 = 0xD1;
/// and the text's `(command, what it needs)`.
const COMMAND: u32 = 0x18;
const LETTER: u32 = 0;
const ERASE: u32 = 1;

/// Calls the game's method at `place` of the table of `object`.
fn method(c: &mut Cpu, object: u32, place: u32, arguments: [u32; 2]) -> u32 {
    let function = c.mem.r32(c.mem.r32(object) + place);
    (c.r[3], c.r[4], c.r[5], c.lr) = (object, arguments[0], arguments[1], 0);
    c.call_indirect(function);
    c.r[3]
}

/// A letter the console's text can hold: one 16-bit unit.
fn unit(letter: char) -> Option<u16> {
    u16::try_from(u32::from(letter)).ok()
}

fn typed(c: &mut Cpu, screen: u32, keyboard: u32, typed: Typed) {
    let popup = method(c, keyboard, POPUP, [0; 2]);
    let covered = popup != 0 && c.mem.r8(popup + POPUP_UP) != 0;
    match typed {
        Typed::Leave if covered => _ = method(c, popup, POPUP_BACK, [0; 2]),
        // (It has its own keys to press, with the pointer.)
        _ if covered => {}
        Typed::Letter(letter) => {
            let Some(letter) = unit(letter) else { return };
            // The letter, no key held with it, and neither Shift nor Caps Lock to follow: in the game's stack.
            let above = c.r[1];
            c.r[1] = above - 0x20;
            c.mem.w32(c.r[1], above);
            let at = c.r[1] + 0x10;
            for (offset, word) in [(0, u32::from(letter) << 16), (4, 0), (8, 0)] {
                c.mem.w32(at + offset, word);
            }
            let text = method(c, keyboard, TEXT, [0; 2]);
            method(c, text, COMMAND, [LETTER, at]);
            c.r[1] = above;
        }
        Typed::Erase => {
            let text = method(c, keyboard, TEXT, [0; 2]);
            method(c, text, COMMAND, [ERASE, 0]);
        }
        Typed::Accept => _ = method(c, screen + HANDLER, ON_OK, [0; 2]),
        Typed::Leave => {
            if popup == 0 || method(c, popup, POPUP_AWAY_BACK, [0; 2]) == 0 {
                method(c, screen + HANDLER, ON_LEAVE, [0; 2]);
            }
        }
    }
}

/// The name screen's turn, each frame: `(where the screen's address is)`.
extern "C" fn hle_name_screen(c: &mut Cpu) {
    let screen = c.mem.r32(c.r[3]);
    original(AT.load(Ordering::Relaxed), c);
    let keyboard = c.mem.r32(screen + KEYBOARD);
    if keyboard == 0 || c.mem.r8(screen + ACCEPTED) != 0 || c.mem.r8(screen + LEFT) != 0 {
        typing::close();
        return;
    }
    if typing::keep_open() {
        eprintln!("[name] the keyboard is up");
    }
    crate::script::reached("name");
    if let Some(what) = typing::take() {
        let saved = c.save_registers();
        typed(c, screen, keyboard, what);
        c.restore_registers(&saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_beyond_16_bits_is_left_out() {
        assert_eq!((unit('ñ'), unit('€'), unit('😀')), (Some(0xF1), Some(0x20AC), None));
    }
}
