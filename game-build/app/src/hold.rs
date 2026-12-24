//! How each event holds the remote, for a player who has none: the keys and the gamepad say what the player means, and
//! this turns it into what a remote held that way says.
//!
//! Some events hold it sideways, the pad under the left thumb and 1 and 2 under the right: its pad is then a quarter
//! turn off, and A and B are out of reach. A gamepad has no 1 and 2, and nobody turns it: there right is right, A is 2
//! and B is 1, with Z for B and C for A. Outside the events the stick moves the choice as the pad does.

use sb4_input::{Remote, button};
use sb4_runtime::Mem;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Hold {
    /// The menus: pointed at the screen.
    Menus,
    /// An event with the remote upright or pointed at the screen.
    Pointed,
    /// The same, and swung only to thrust it at the screen.
    Thrust,
    Sideways,
}

static HOLD: AtomicU8 = AtomicU8::new(Hold::Menus as u8);

/// The events whose own page (`How to Hold`) asks for the remote sideways, played with it alone.
const SIDEWAYS: [&str; 14] = [
    "GAME_BEACHVOLLEY",
    "GAME_BICYCLE",
    "GAME_EQUESTRIAN",
    "GAME_FOOTBALL",
    "GAME_DREAM_DISCUS",
    "GAME_DREAM_EQUESTRIAN",
    "GAME_DREAM_FENCING",
    "GAME_DREAM_HURDLES",
    "GAME_DREAM_LONGJUMP",
    "GAME_DREAM_SAILING",
    "GAME_DREAM_SPRINT",
    "GAME_DREAM_SYNCHRO",
    "GAME_DREAM_TRAMPOLINE",
    "GAME_DREAM_UNEVENBARS",
];

/// How far the stick is pushed, of 1, to count as the pad.
const PUSHED: f32 = 0.5;

fn hold_of(module: &str) -> Option<Hold> {
    module.starts_with("GAME_").then(|| match module {
        "GAME_FENCING" => Hold::Thrust,
        _ if SIDEWAYS.contains(&module) => Hold::Sideways,
        _ => Hold::Pointed,
    })
}

/// The game took in the module `name`, without its ending.
pub fn loaded(name: &str) {
    if let Some(hold) = hold_of(name) {
        HOLD.store(hold as u8, Ordering::Relaxed);
    }
}

/// The game took the module `name` out.
pub fn unloaded(name: &str) {
    if hold_of(name).is_some() {
        HOLD.store(Hold::Menus as u8, Ordering::Relaxed);
    }
}

/// Where the game keeps the list of its services, and the place in it of the one with the system's state.
const SERVICES: u32 = 0x8061_12A8;
const SYSTEM_STATE: u32 = 0x8053_4AF8;
/// In it: what is paused (`CPauseControl`'s, that its `IsPause` looks at), a bit for each thing, or 0.
const PAUSED: u32 = 0x44;

/// Whether the game's own pause menu is up. It has the pad as every menu, however the event holds the remote.
fn paused(mem: Mem) -> bool {
    let follow = |address: u32| (address != 0).then(|| mem.r32(address)).filter(|&to| to != 0);
    let state = follow(SERVICES).and_then(follow).and_then(|list| follow(list + 4 * mem.r32(SYSTEM_STATE)));
    state.is_some_and(|state| mem.r32(state + PAUSED) != 0)
}

/// The remote as the game is to have it, from what the player does. (A real one is held as the game asks already.)
pub fn as_held(remote: Remote, mem: Mem) -> Remote {
    if remote.real.is_some() {
        return remote;
    }
    match HOLD.load(Ordering::Relaxed) {
        hold if hold == Hold::Sideways as u8 && !paused(mem) => sideways(with_stick_as_pad(remote)),
        hold if hold == Hold::Pointed as u8 && !paused(mem) => remote,
        hold if hold == Hold::Thrust as u8 && !paused(mem) => Remote { thrust: true, ..remote },
        _ => with_stick_as_pad(remote),
    }
}

fn with_stick_as_pad(mut remote: Remote) -> Remote {
    let [x, y] = remote.stick;
    for (pushed, pad) in [(x, button::RIGHT), (-x, button::LEFT), (y, button::UP), (-y, button::DOWN)] {
        if pushed > PUSHED {
            remote.buttons |= pad;
        }
    }
    remote
}

/// What the player's buttons are on a remote held sideways, its pad to the left: up is its right, right its down.
const TURNED: [(u32, u32); 8] = [
    (button::UP, button::RIGHT),
    (button::RIGHT, button::DOWN),
    (button::DOWN, button::LEFT),
    (button::LEFT, button::UP),
    // A too: it is what goes on where the game shows something.
    (button::A, button::TWO | button::A),
    (button::B, button::ONE),
    (button::Z, button::B),
    (button::C, button::A),
];

fn sideways(mut remote: Remote) -> Remote {
    let same = remote.buttons & !TURNED.iter().fold(0, |all, (from, _)| all | from);
    remote.buttons = TURNED.iter().filter(|(from, _)| remote.buttons & from != 0).fold(same, |all, (_, to)| all | to);
    // To the player's right is towards the remote's tail, and away from the player its right side.
    remote.lean = remote.lean.map(|[right, forwards]| [forwards, -right]);
    // (The stick is the pad here, and does not say which way a shake goes: these events want it up and down.)
    remote.stick = [0.0; 2];
    remote
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_held_sideways_is_a_quarter_turn_off() {
        let player = Remote { buttons: button::RIGHT | button::B | button::PLUS, lean: Some([0.5, 0.25]), ..Remote::default() };
        let turned = sideways(player);
        assert_eq!((turned.buttons, turned.lean), (button::DOWN | button::ONE | button::PLUS, Some([0.25, -0.5])));
        // The remote's own 1 and 2 are where they were.
        assert_eq!(sideways(Remote { buttons: button::ONE | button::TWO, ..Remote::default() }).buttons, button::ONE | button::TWO);
    }

    #[test]
    fn the_stick_is_the_pad() {
        let pushed = |stick| with_stick_as_pad(Remote { stick, ..Remote::default() }).buttons;
        assert_eq!((pushed([0.0, 1.0]), pushed([-0.8, -0.6]), pushed([0.3, 0.3])), (button::UP, button::LEFT | button::DOWN, 0));
    }

    #[test]
    fn only_events_are_held_in_some_way() {
        assert_eq!((hold_of("TITLE"), hold_of("GAME_RUN100M"), hold_of("GAME_FOOTBALL")), (None, Some(Hold::Pointed), Some(Hold::Sideways)));
    }
}
