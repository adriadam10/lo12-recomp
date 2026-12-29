//! What plays the game on a keyboard, a mouse and a gamepad: recomp-wii's own, and what this game asks for besides.

use wii_settings::{Action, GamepadBind, InputSettings, PadButton, Slot};

/// The events show "− View Controls" in a corner, and View is the program's menu: − is the left stick's click, which nothing else had.
pub fn controls() -> InputSettings {
    let mut input = InputSettings::as_in_the_readme();
    input.gamepad.set_slot(Action::Minus, Slot::Main, Some(GamepadBind::Button(PadButton::LeftThumb)));
    input
}
