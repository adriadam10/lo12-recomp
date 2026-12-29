//! Every key and button that does something is in the README's table of controls. What the base brings bound and nobody
//! wrote down reached the players once: the left stick's click ran the game at four times its speed (#2).

#[path = "../src/controls.rs"]
mod controls;

use wii_settings::Action;

/// The table's row for an action, by how it begins.
fn row(action: Action) -> &'static str {
    use Action::*;
    match action {
        StickUp | StickDown | StickLeft | StickRight => "| Tilt",
        A => "| A ",
        B => "| B ",
        Shake => "| Shake",
        Z | C => "| Z, C",
        DpadUp | DpadDown | DpadLeft | DpadRight => "| D-pad",
        One | Two | Minus | Plus => "| 1, 2, −, +",
    }
}

/// The README's words for a key or button, from its name here.
fn words(name: &str) -> String {
    let said = match name {
        "Enter" => "return",
        "ShiftLeft" => "left shift",
        "ControlLeft" => "left ctrl",
        "Left" => "left click",
        "Right" => "right click",
        "Middle" => "middle click",
        "LeftStickX" | "LeftStickY" => "left stick",
        "LeftTrigger" => "left shoulder",
        "RightTrigger" => "right shoulder",
        "LeftTrigger2" => "left trigger",
        "RightTrigger2" => "right trigger",
        "LeftThumb" => "left stick's click",
        _ if name.starts_with("Arrow") => "arrows",
        _ if name.starts_with("DPad") => "d-pad",
        _ => name.trim_start_matches("Key").trim_start_matches("Digit"),
    };
    said.to_lowercase()
}

/// `Key(KeyW)`, `Axis(LeftStickX, Positive)`: the name inside.
fn name(bind: &impl std::fmt::Debug) -> String {
    let text = format!("{bind:?}");
    text.split(['(', ',', ')']).nth(1).unwrap_or(&text).to_string()
}

#[test]
fn every_control_is_in_the_readme() {
    let readme = include_str!("../../../README.md");
    let input = controls::controls();
    let keys = input.keyboard.iter_all().filter_map(|(action, _, bind)| Some((2, action, name(&bind?))));
    let buttons = input.gamepad.iter_all().filter_map(|(action, _, bind)| Some((3, action, name(&bind?))));
    let missing: Vec<String> = keys
        .chain(buttons)
        .filter(|(column, action, name)| {
            let line = readme.lines().find(|line| line.starts_with(row(*action))).unwrap_or_default();
            let cell = line.split('|').nth(*column).unwrap_or_default().to_lowercase();
            !cell.split([',', ';', ':']).flat_map(|part| part.split(" or ")).any(|part| part.trim() == words(name) || part.split_whitespace().any(|word| word == words(name)))
        })
        .map(|(_, action, name)| format!("{action:?}: {name}"))
        .collect();
    assert!(missing.is_empty(), "not in the README's table: {missing:?}");
    assert!(input.fast_forward_key.0.is_none() && input.fast_forward_button.0.is_none(), "the README says nothing of a fast-forward");
}
