//! How each event holds the remote, for a player who has none: the keys and the gamepad say what the player means, and
//! this turns it into what a remote held that way says.
//!
//! Some events hold it sideways, the pad under the left thumb and 1 and 2 under the right: its pad is then a quarter
//! turn off, and A and B are out of reach. A gamepad has no 1 and 2, and nobody turns it: there right is right, A is 2
//! and B is 1, with Z for B and C for A. Outside the events the stick moves the choice as the pad does.

use wii_input::{Remote, button};
use wii_runtime::Mem;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Hold {
    /// The menus, and London Party: the stick is the pad.
    Menus,
    /// An event, with the remote upright or pointed at the screen unless the game wants it sideways.
    Pointed,
    /// The same, and swung only to thrust it at the screen.
    Thrust,
}

static HOLD: AtomicU8 = AtomicU8::new(Hold::Menus as u8);
/// Whether the players' buttons are now those of a remote held sideways.
static SIDEWAYS_NOW: AtomicBool = AtomicBool::new(false);

/// Whether their stick is now the remote's pad too.
static STICK_IS_PAD: AtomicBool = AtomicBool::new(true);

pub fn sideways_now() -> bool {
    SIDEWAYS_NOW.load(Ordering::Relaxed)
}

pub fn stick_is_pad() -> bool {
    STICK_IS_PAD.load(Ordering::Relaxed)
}

/// How far the stick is pushed, of 1, to count as the pad.
const PUSHED: f32 = 0.5;

fn hold_of(module: &str) -> Option<Hold> {
    module.starts_with("GAME_").then_some(match module {
        "GAME_FENCING" => Hold::Thrust,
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
/// In it: how what is being played has the remote held, which the game's `IsCtrlSideway` goes by: always sideways, or
/// sideways unless it has a Nunchuk (ours never does). The rest is upright, and the menus.
const WANTED: u32 = 0xAC;
const SIDEWAYS: [u32; 2] = [1, 3];

/// The service with the system's state, once the game has made it.
fn system_state(mem: Mem) -> Option<u32> {
    let follow = |address: u32| (address != 0).then(|| mem.r32(address)).filter(|&to| to != 0);
    follow(SERVICES).and_then(follow).and_then(|list| follow(list + 4 * mem.r32(SYSTEM_STATE)))
}

/// Whether the game's own pause menu is up. It has the pad as every menu, however the event holds the remote.
fn paused(mem: Mem) -> bool {
    system_state(mem).is_some_and(|state| mem.r32(state + PAUSED) != 0)
}

/// Whether the game wants the remote sideways now. It says so in the events that do and all over London Party, which is
/// one module with its map, its games and its stickers (#3).
fn wanted_sideways(mem: Mem) -> bool {
    system_state(mem).is_some_and(|state| SIDEWAYS.contains(&mem.r32(state + WANTED)))
}

/// How much further the stick leans the remote to a side with Z, a button that a remote without a Nunchuk does not have: past
/// upside down, 110 degrees. The trampoline takes a twist for one that has the buttons under it while it still pulls to
/// its side by 0.8 g (`GAME_TRAMPOLINE.rso` 0x19af8), and with no more than the 60 of a lean its somersaults had none.
const TURNED_OVER: f32 = 110.0 / 60.0;

/// How far the player leans the remote, 1 being what the stick alone does, to its right and forwards.
pub fn leant_by(player: &Remote, mem: Mem) -> [f32; 2] {
    let points = HOLD.load(Ordering::Relaxed) != Hold::Menus as u8 && !wanted_sideways(mem);
    if points { leant_upright(player) } else { player.stick }
}

/// The same with the remote pointed at the screen, where up raises it: that is the pose with the arms up, and down the one
/// with them down (synchronized swimming, #2). Sideways, up leans it away.
fn leant_upright(player: &Remote) -> [f32; 2] {
    let [right, up] = player.stick;
    if player.buttons & button::Z != 0 { [right * TURNED_OVER, 0.0] } else { [right, -up] }
}

/// The remote as the game is to have it, from what the player does. (A real one is held as the game asks already.)
pub fn as_held(remote: Remote, mem: Mem) -> Remote {
    if remote.real.is_some() {
        return remote;
    }
    let paused = paused(mem);
    let turned = !paused && wanted_sideways(mem);
    let hold = HOLD.load(Ordering::Relaxed);
    SIDEWAYS_NOW.store(turned, Ordering::Relaxed);
    STICK_IS_PAD.store(paused || turned || hold == Hold::Menus as u8, Ordering::Relaxed);
    if paused {
        return with_stick_as_pad(remote);
    }
    match hold {
        _ if turned => sideways(with_stick_as_pad(remote)),
        hold if hold == Hold::Pointed as u8 => remote,
        hold if hold == Hold::Thrust as u8 => Remote { thrust: true, ..remote },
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
    remote.pull = remote.pull.map(|[right, down, tail]| [-tail, down, right]);
    // (The stick is the pad here, and does not say which way a shake goes: these events want it up and down.)
    remote.stick = [0.0; 2];
    remote
}

#[cfg(test)]
mod tests {
    use super::*;
    use wii_input::kpad::held;

    #[test]
    fn a_remote_held_sideways_is_a_quarter_turn_off() {
        let player = Remote { buttons: button::RIGHT | button::B | button::PLUS, lean: Some([0.5, 0.25]), ..Remote::default() };
        let turned = sideways(player);
        assert_eq!((turned.buttons, turned.lean), (button::DOWN | button::ONE | button::PLUS, Some([0.25, -0.5])));
        // What it feels turns as its lean does.
        let felt = |lean| sideways(Remote { pull: Some(held(lean)), ..Remote::default() }).pull;
        for lean in [[0.5, 0.0], [0.0, 0.25]] {
            let (got, want) = (felt(Some(lean)).unwrap(), held(Some([lean[1], -lean[0]])));
            assert!(got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-6), "{got:?} {want:?}");
        }
        // The remote's own 1 and 2 are where they were.
        assert_eq!(sideways(Remote { buttons: button::ONE | button::TWO, ..Remote::default() }).buttons, button::ONE | button::TWO);
    }

    #[test]
    fn with_z_the_stick_turns_the_remote_over() {
        let feels = |buttons, stick| held(Some(leant_upright(&Remote { buttons, stick, ..Remote::default() }).map(|push| push * std::f32::consts::FRAC_PI_3)));
        // The buttons under it, and still to its side: a twist, for the trampoline.
        for side in [1.0, -1.0] {
            let [x, y, z] = feels(button::Z, [side, 0.3]);
            assert!(x * side < -0.8 && y > 0.0 && z.abs() <= 0.3, "{:?}", [x, y, z]);
        }
        assert!(feels(0, [1.0, 0.0])[1] < 0.0);
        // Up raises it, but not with Z.
        assert_eq!((leant_upright(&Remote { stick: [0.0, 1.0], ..Remote::default() }), feels(button::Z, [0.0, 1.0])), ([0.0, -1.0], held(None)));
    }

    #[test]
    fn the_stick_is_the_pad() {
        let pushed = |stick| with_stick_as_pad(Remote { stick, ..Remote::default() }).buttons;
        assert_eq!((pushed([0.0, 1.0]), pushed([-0.8, -0.6]), pushed([0.3, 0.3])), (button::UP, button::LEFT | button::DOWN, 0));
    }

    #[test]
    fn only_events_are_held_in_some_way() {
        assert_eq!((hold_of("TITLE"), hold_of("GAME_RUN100M"), hold_of("GAME_FOOTBALL")), (None, Some(Hold::Pointed), Some(Hold::Pointed)));
    }
}
