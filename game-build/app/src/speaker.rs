//! The speaker of each virtual Wii Remote, heard on the PC.
//!
//! The game mixes the remotes' sounds itself: 40 samples at 6000 Hz each time, which it encodes with the WENC library and
//! hands to `WPADSendStreamData`. Here its `WPADControlSpeaker` commands switch the virtual speaker on, answered through
//! their callbacks a little later as the Bluetooth link would, and the samples are taken just before they are encoded.
//!
//! Adapted from FaceShip's `game/app/src/remote.rs` (GPL-3.0, commit 3aef365). Unlike there, what is encoded is not told
//! apart by channel: the sound library encodes a remote's packet and sends it before the next remote's.

use crate::code::original;
use crate::remote::{ERR_NONE, call_guest, connected};
use crate::sound;
use wii_runtime::{Cpu, GuestFn, Mem, clock};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

/// What of `lo12.cfg` is here.
pub const HOOKS: [(&str, GuestFn); 5] = [
    ("wpad_control_speaker", hle_wpad_control_speaker),
    ("wpad_is_speaker_enabled", hle_wpad_is_speaker_enabled),
    ("wpad_can_send_stream_data", hle_wpad_can_send_stream_data),
    ("wenc_get_encode_data", hle_wenc_get_encode_data),
    ("wpad_send_stream_data", hle_wpad_send_stream_data),
];

/// What the remote's configuration (rate value 2000) makes of its 12 MHz clock.
const RATE: u32 = 6000;
/// 20 bytes of 4-bit ADPCM.
const PACKET_SAMPLES: usize = 40;
/// A packet is not accepted while this many samples (50 ms) wait to be played.
const MAX_BACKLOG: usize = 300;
/// How long the Bluetooth link takes over each command, in nanoseconds of the game's clock.
const ENABLE_TIME: u64 = 100_000_000;
const COMMAND_TIME: u64 = 30_000_000;
/// The speaker volume WPAD loaded from the console's settings (`BT.SPKV`, 0 to 127), from the small data's register: what
/// `WPADGetSpeakerVolume` (80344350) reads, and the HOME menu sets.
const VOLUME: u32 = -0x6FD9i32 as u32;
/// `WPADSendStreamData`'s answer when the packet cannot be taken.
const ERR_NOT_SENT: u32 = -2i32 as u32;

/// A command on its way: its number, the callback that is told, and when it takes effect.
struct Command {
    number: u32,
    callback: u32,
    due: u64,
}

struct Link {
    enabled: bool,
    playing: bool,
    muted: bool,
    commands: VecDeque<Command>,
}

static LINKS: [Mutex<Link>; 2] = [const { Mutex::new(Link::new()) }; 2];
/// What each speaker has been sent: how many packets, and the loudest sample.
static SENT: [(AtomicU32, AtomicU32); 2] = [const { (AtomicU32::new(0), AtomicU32::new(0)) }; 2];
/// The packet being encoded.
static PACKET: Mutex<Option<[i16; PACKET_SAMPLES]>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn link(chan: u32) -> MutexGuard<'static, Link> {
    lock(&LINKS[chan as usize])
}

const DISABLE: u32 = 0;
const ENABLE: u32 = 1;
const MUTE: u32 = 2;
const UNMUTE: u32 = 3;
const PLAY: u32 = 4;
const ENABLE_AGAIN: u32 = 5;

impl Link {
    const fn new() -> Link {
        Link { enabled: false, playing: false, muted: false, commands: VecDeque::new() }
    }

    /// Takes a command; false when it needs no time, as switching off a speaker that is off.
    fn order(&mut self, number: u32, callback: u32, now: u64) -> bool {
        if number == DISABLE && !self.enabled && self.commands.is_empty() {
            return false;
        }
        let time = if matches!(number, ENABLE | ENABLE_AGAIN) { ENABLE_TIME } else { COMMAND_TIME };
        let start = self.commands.back().map_or(now, |last| last.due.max(now));
        self.commands.push_back(Command { number, callback, due: start + time });
        true
    }

    /// Applies the next command whose time has come, and gives its callback and whether the speaker went quiet.
    fn finish(&mut self, now: u64) -> Option<(u32, bool)> {
        let command = self.commands.pop_front_if(|command| command.due <= now)?;
        match command.number {
            ENABLE | ENABLE_AGAIN => (self.enabled, self.playing, self.muted) = (true, false, false),
            PLAY => self.playing = self.enabled,
            UNMUTE => self.muted = false,
            MUTE => self.muted = true,
            DISABLE => (self.enabled, self.playing, self.muted) = (false, false, false),
            _ => {}
        }
        Some((command.callback, matches!(command.number, MUTE | DISABLE)))
    }

    fn streaming(&self) -> bool {
        self.enabled && self.playing && !self.muted
    }
}

/// Writes in the log what each speaker has been sent.
pub fn report() {
    for (chan, (packets, loudest)) in SENT.iter().enumerate() {
        let (packets, loudest) = (packets.load(Ordering::Relaxed), loudest.load(Ordering::Relaxed));
        let state = if enabled(chan as u32) { "on" } else { "off" };
        eprintln!("[speaker] remote {}: {state}, {packets} packets, loudest sample {loudest}", chan + 1);
    }
}

/// Whether the speaker of `chan` is on.
pub fn enabled(chan: u32) -> bool {
    link(chan).enabled
}

/// Calls the callbacks of the commands that have finished, from the game's own read of the remote.
pub fn finish(c: &mut Cpu, chan: u32) {
    // (The lock is let go before the callback, which may give the next command.)
    loop {
        let Some((callback, silenced)) = link(chan).finish(clock::now()) else { return };
        if silenced {
            sound::speaker_clear(chan);
        }
        if callback != 0 {
            call_guest(c, callback, chan, ERR_NONE);
        }
    }
}

/// `WPADControlSpeaker(channel, command, callback)`.
extern "C" fn hle_wpad_control_speaker(c: &mut Cpu) {
    let (chan, command, callback) = (c.r[3], c.r[4], c.r[5]);
    if !connected(chan) {
        original(0x8034_2d50, c);
        return;
    }
    let waits = link(chan).order(command, callback, clock::now());
    if !waits && callback != 0 {
        call_guest(c, callback, chan, ERR_NONE);
    }
    c.r[3] = ERR_NONE;
}

/// `WPADIsSpeakerEnabled(channel)`.
extern "C" fn hle_wpad_is_speaker_enabled(c: &mut Cpu) {
    if !connected(c.r[3]) {
        original(0x8034_2d00, c);
        return;
    }
    c.r[3] = enabled(c.r[3]) as u32;
}

/// `WPADCanSendStreamData(channel)`.
extern "C" fn hle_wpad_can_send_stream_data(c: &mut Cpu) {
    let chan = c.r[3];
    if !connected(chan) {
        original(0x8034_4520, c);
        return;
    }
    let streaming = link(chan).streaming();
    // (What waits is played by the host's clock, and a test run goes by the game's alone.)
    c.r[3] = (streaming && (clock::is_stepped() || sound::speaker_backlog(chan) < MAX_BACKLOG)) as u32;
}

/// `WENCGetEncodeData(info, first, samples, how many, out)`: the samples are kept for the send that follows, and the
/// encoding runs as ever.
extern "C" fn hle_wenc_get_encode_data(c: &mut Cpu) {
    let (pcm, count) = (c.r[5], c.r[6]);
    if count as usize == PACKET_SAMPLES && Mem::is_ram(pcm, 2 * count) {
        let mem = c.mem;
        *lock(&PACKET) = Some(std::array::from_fn(|i| mem.r16(pcm + 2 * i as u32) as i16));
    }
    original(0x8033_c694, c);
}

/// `WPADSendStreamData(channel, data, length)`.
extern "C" fn hle_wpad_send_stream_data(c: &mut Cpu) {
    let (chan, length) = (c.r[3], c.r[5]);
    if !connected(chan) {
        original(0x8034_45b0, c);
        return;
    }
    let packet = lock(&PACKET).take().filter(|_| link(chan).streaming() && length as usize == PACKET_SAMPLES / 2);
    c.r[3] = match packet {
        Some(samples) => {
            let (packets, loudest) = &SENT[chan as usize];
            packets.fetch_add(1, Ordering::Relaxed);
            loudest.fetch_max(samples.iter().map(|s| s.unsigned_abs() as u32).max().unwrap_or(0), Ordering::Relaxed);
            let volume = c.mem.r8(c.r[13].wrapping_add(VOLUME));
            sound::speaker_push(chan, &samples, RATE, volume as f32 / 127.0);
            ERR_NONE
        }
        None => ERR_NOT_SENT,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_take_effect_in_order_and_in_time() {
        let (mut link, start) = (Link::new(), 0);
        let after = |ms: u64| start + ms * 1_000_000;
        assert!(!link.order(DISABLE, 1, start), "off already");
        assert!(link.order(ENABLE, 2, start) && link.order(PLAY, 3, start));
        assert_eq!(link.finish(after(99)), None);
        assert_eq!(link.finish(after(100)), Some((2, false)));
        assert_eq!((link.finish(after(129)), link.streaming()), (None, false));
        assert_eq!((link.finish(after(130)), link.streaming()), (Some((3, false)), true));
        assert!(link.order(MUTE, 0, after(200)));
        assert_eq!((link.finish(after(230)), link.streaming()), (Some((0, true)), false));
    }
}
