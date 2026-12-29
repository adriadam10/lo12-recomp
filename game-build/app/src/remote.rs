//! The players' Wii Remotes: the first on channel 0, played with the keyboard, mouse or a gamepad (`wii-input`), and a
//! second one on channel 1 while a second gamepad is connected.
//!
//! The game reads its controllers each frame with `WPADProbe` and `KPADReadEx`. Here both answer for the virtual
//! remotes, with the records `wii_input::kpad` makes from the players' input; the other channels have none, and the
//! Bluetooth stack underneath stays idle. Their speakers: speaker.rs.
//!
//! Adapted from FaceShip's `game/app/src/remote.rs` (GPL-3.0, commit 3aef365), without what is Super Mario Galaxy 2's own.

use crate::code::original;
use crate::speaker;
use wii_input::kpad::{self, Repeat, STATUS_SIZE, Synth};
use wii_runtime::{Cpu, GuestFn, clock};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 4] = [
    ("wpad_probe", hle_wpad_probe),
    ("kpad_read_ex", hle_kpad_read_ex),
    ("wpad_get_info_async", hle_wpad_get_info_async),
    ("wpad_control_motor", hle_wpad_control_motor),
];

pub const ERR_NONE: u32 = 0;
const ERR_NO_CONTROLLER: u32 = -2i32 as u32;

/// How far the stick leans the remote when pushed all the way, in radians: 60 degrees.
const STICK_LEAN: f32 = std::f32::consts::FRAC_PI_3;
/// The most the stick's lean moves in a second, in full pushes: a key goes all the way at once, and a hand does not.
const LEAN_SPEED: f32 = 5.0;

/// The stick after `elapsed` seconds of following `to` from `from`.
fn follow(from: [f32; 2], to: [f32; 2], elapsed: f32) -> [f32; 2] {
    let most = LEAN_SPEED * elapsed;
    std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]).clamp(-most, most))
}

/// How hard the remote is pulled outwards while it is swung round, in g.
const SWUNG_ROUND: f32 = 3.0;
/// The stick going round at least this fast, in radians a second, swings the remote round: a turn in a bit over a second.
/// (The hammer, the ribbon and synchronized swimming look at how the pull changes, and a lean says too little there.)
const ROUND_SPEED: f32 = 5.0;
/// How far the stick is pushed, of 1, for its turning to count, the fastest it counts as, and over how many seconds it is
/// followed: a stick thrown from one side to the other does not go round.
const ROUND_PUSHED: f32 = 0.6;
const ROUND_MOST: f32 = 25.0;
const ROUND_FOLLOWS: f32 = 0.15;

/// The stick going round and round.
#[derive(Default)]
struct Round {
    angle: Option<f32>,
    speed: f32,
}

impl Round {
    /// What the remote feels with the stick at `stick`, `elapsed` seconds after the last read, if it is swung round.
    fn read(&mut self, stick: [f32; 2], elapsed: f32) -> Option<[f32; 3]> {
        let [x, y] = stick;
        let far = x.hypot(y);
        if far < ROUND_PUSHED {
            *self = Self::default();
            return None;
        }
        let angle = y.atan2(x);
        if let Some(before) = self.angle.replace(angle)
            && elapsed > 0.0
        {
            use std::f32::consts::{PI, TAU};
            let turned = (angle - before + PI).rem_euclid(TAU) - PI;
            let speed = (turned / elapsed).clamp(-ROUND_MOST, ROUND_MOST);
            self.speed += (speed - self.speed) * (elapsed / ROUND_FOLLOWS).min(1.0);
        }
        (self.speed.abs() > ROUND_SPEED).then(|| [SWUNG_ROUND * x / far, -SWUNG_ROUND * y / far, 0.0])
    }
}

struct Reader {
    /// The stick as the remote's lean follows it.
    leant: [f32; 2],
    round: Round,
    synth: Synth,
    repeat: Repeat,
    /// When, by the game's clock, it was last read.
    last_read: Option<u64>,
}

static READERS: Mutex<[Option<Reader>; 2]> = Mutex::new([None, None]);
/// The first player's remote is always there; the second's, since the last read that found it.
static SECOND: AtomicBool = AtomicBool::new(false);

/// Whether `chan` has a virtual remote.
pub fn connected(chan: u32) -> bool {
    chan == 0 || (chan == 1 && SECOND.load(Ordering::Acquire))
}

/// Calls the game's `callback(channel, result)`, and leaves the registers as they were.
pub fn call_guest(c: &mut Cpu, callback: u32, chan: u32, result: u32) {
    let saved = c.save_registers();
    (c.r[3], c.r[4], c.lr) = (chan, result, 0);
    c.call_indirect(callback);
    c.restore_registers(&saved);
}

/// `WPADProbe(channel, device type)`.
extern "C" fn hle_wpad_probe(c: &mut Cpu) {
    let (chan, device) = (c.r[3], c.r[4]);
    let (kind, result) = if connected(chan) { (kpad::DEV_CORE, ERR_NONE) } else { (kpad::DEV_NONE, ERR_NO_CONTROLLER) };
    if device != 0 {
        c.mem.w32(device, kind as u32);
    }
    c.r[3] = result;
}

/// The remote of the player on `chan` as it is held now, or was in the recording that is played.
fn sample(chan: u32) -> Option<wii_input::Remote> {
    let remote = wii_orders::through(chan as usize, || match chan {
        0 => Some(wii_input::sample()),
        1 => wii_input::sample_second(),
        _ => None,
    });
    if chan == 1 && SECOND.swap(remote.is_some(), Ordering::AcqRel) != remote.is_some() {
        eprintln!("[input] second player's Wii Remote {}", if remote.is_some() { "connected" } else { "gone" });
    }
    remote
}

/// `KPADReadEx(channel, records, how many fit, result)`: the number of records, newest first.
extern "C" fn hle_kpad_read_ex(c: &mut Cpu) {
    let (chan, records, length, result) = (c.r[3], c.r[4], c.r[5], c.r[6]);
    let mem = c.mem;
    let Some(mut remote) = sample(chan) else {
        if length > 0 {
            mem.w8(records + 0x5C, kpad::DEV_NONE);
            mem.w8(records + 0x5D, ERR_NO_CONTROLLER as u8);
            mem.w8(records + 0x5F, 0);
        }
        if result != 0 {
            mem.w32(result, ERR_NO_CONTROLLER);
        }
        c.r[3] = 0;
        return;
    };
    let samples = {
        let mut readers = READERS.lock().unwrap_or_else(|e| e.into_inner());
        let reader = readers[chan as usize].get_or_insert_with(|| Reader { leant: [0.0; 2], round: Round::default(), synth: Synth::core(), repeat: Repeat::default(), last_read: None });
        let now = clock::now();
        let elapsed = reader.last_read.map_or(0.0, |t| now.saturating_sub(t) as f64 / 1e9);
        reader.last_read = Some(now);
        // The game is told of a remote without a Nunchuk, so the stick is free, and it leans the remote, but for a real
        // one. A gamepad with sensors leans it too, and the stick more.
        reader.leant = follow(reader.leant, crate::hold::leant_by(remote.stick, mem), elapsed as f32);
        let round = reader.round.read(remote.stick, elapsed as f32);
        if remote.real.is_none() && reader.leant != [0.0; 2] {
            let lean = Some(reader.leant.map(|push| push * STICK_LEAN));
            let more = kpad::held(lean);
            let rest = kpad::held(None);
            remote.pull = round.or(remote.pull.map(|pull| std::array::from_fn(|axis| pull[axis] + more[axis] - rest[axis])));
            remote.lean = lean;
        }
        let remote = crate::hold::as_held(remote, mem);
        reader.synth.read(&remote, elapsed, length as usize, &mut reader.repeat)
    };
    for (i, record) in samples.iter().enumerate() {
        mem.write_bytes(records + (i * STATUS_SIZE) as u32, &record.to_bytes());
    }
    if result != 0 {
        mem.w32(result, ERR_NONE);
    }
    speaker::finish(c, chan);
    c.r[3] = samples.len() as u32;
}

/// `WPADGetInfoAsync(channel, info, callback)`: the battery and what the remote has on.
extern "C" fn hle_wpad_get_info_async(c: &mut Cpu) {
    let (chan, info, callback) = (c.r[3], c.r[4], c.r[5]);
    if !connected(chan) {
        original(0x8034_22d0, c);
        return;
    }
    if info != 0 {
        let (battery, low) = wii_input::real_battery(chan as usize).unwrap_or((4, false));
        let (battery, low) = (battery.min(4), (low || battery == 0) as u32);
        for (offset, value) in [(0x00, 1), (0x04, speaker::enabled(chan) as u32), (0x08, 0), (0x0C, low), (0x10, 0)] {
            c.mem.w32(info + offset, value);
        }
        c.mem.write_bytes(info + 0x14, &[battery, 0x1, 0, 0]);
    }
    if callback != 0 {
        call_guest(c, callback, chan, ERR_NONE);
    }
    c.r[3] = ERR_NONE;
}

/// `WPADControlMotor(channel, on)`.
extern "C" fn hle_wpad_control_motor(c: &mut Cpu) {
    let on = c.r[4] == 1;
    match c.r[3] {
        0 => wii_input::rumble(on),
        1 if connected(1) => wii_input::rumble_second(on),
        _ => original(0x8034_24f0, c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_going_round_swings_the_remote_round() {
        let mut round = Round::default();
        let mut go = |angle: f32| round.read([angle.cos(), angle.sin()], 1.0 / 60.0);
        // Two turns a second: soon it is swung, outwards to where the stick is.
        let last = (0..30).map(|i| go(std::f32::consts::TAU * i as f32 / 30.0)).last().flatten().unwrap();
        assert!((last[0].hypot(last[1]) - SWUNG_ROUND).abs() < 1e-3 && last[0] > 0.0 && last[1] > 0.0, "{last:?}");
        // Held still it is only leant again.
        assert_eq!((0..30).map(|_| go(0.0)).last(), Some(None));
        // Thrown from side to side, never.
        let mut round = Round::default();
        for _ in 0..10 {
            for x in [1.0, 0.3, -0.3, -1.0, -1.0, -0.3, 0.3, 1.0] {
                assert_eq!(round.read([x, 0.0], 1.0 / 60.0), None);
            }
        }
    }

    #[test]
    fn the_lean_follows_the_stick_as_a_hand_would() {
        let tenth = follow([0.0; 2], [1.0, -0.2], 0.1);
        assert_eq!(tenth, [0.5, -0.2]);
        assert_eq!(follow(tenth, [1.0, -0.2], 1.0), [1.0, -0.2]);
        assert_eq!(follow([1.0, 0.0], [0.0; 2], 1.0), [0.0; 2]);
    }
}
