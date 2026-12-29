//! The buttons in the game's pictures, which are the Wii Remote's, shown as those of what the player uses (recomp-wii's
//! `wii_render::buttons`). `buttons.txt` says which of the game's textures have them, and where.

use crate::hold;
use wii_render::buttons::{Buttons, Prompts, Wii};

pub const BUTTONS: Buttons = Buttons { pictures: include_str!("buttons.txt"), stands_for };

/// The one of the player's that does what the game shows `wii` for: where the remote is held sideways its buttons changed places
/// (hold.rs). A gamepad has a pad of its own; a keyboard's is better known by the keys of the stick, where that is the pad.
fn stands_for(wii: Wii, prompts: Prompts) -> Wii {
    match (wii, hold::sideways_now()) {
        (Wii::Dpad, _) if prompts == Prompts::KeyboardMouse && hold::stick_is_pad() => Wii::Stick,
        (Wii::Two, true) => Wii::A,
        (Wii::One, true) => Wii::B,
        (Wii::B, true) => Wii::Z,
        _ => wii,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_of_textures_is_right() {
        assert_eq!(wii_render::buttons::check(super::BUTTONS.pictures), Ok(()));
    }
}
