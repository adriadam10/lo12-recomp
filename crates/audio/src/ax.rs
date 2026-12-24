//! The AX audio program, the SDK's own mixer, which this game uploads to the DSP: run at a high level.
//!
//! Each 3 ms frame (96 samples at 32 kHz) the game sends a list of commands: set up the mixing
//! buffers, run the list of voices, pass the auxiliary buses through the processor's effects, and
//! write the mix where the audio interface plays it from.
//!
//! Ported from wiikit's `runtime/ax.cpp` (MIT, commit a60fb59), which follows Dolphin's description of
//! the program. The voice blocks are those of the SDK of 2009 and 2010. `ax_coefficients.bin` is the
//! resampler's filter table from Dolphin's free replacement of the DSP's ROM.

use crate::dac::{Mail, Next};
use sb4_runtime::Mem;

/// The versions of the program whose voice blocks have this layout.
const VERSIONS: [u32; 2] = [0x347112BA, 0x4CC52064];

const SAMPLES: usize = 96;
/// Samples a frame of a Wii Remote's speaker, at 6 kHz.
const REMOTE_SAMPLES: usize = 18;

const DSP_INIT: u32 = 0xDCD1_0000;
const DSP_RESUME: u32 = 0xDCD1_0001;
const DSP_YIELD: u32 = 0xDCD1_0002;
const MAIL_LIST: u32 = 0xBABE;
const MAIL_RESUME: u32 = 0xCDD1_0000;
const MAIL_NEW_PROGRAM: u32 = 0xCDD1_0001;
const MAIL_RESET: u32 = 0xCDD1_0002;
const MAIL_CONTINUE: u32 = 0xCDD1_0003;
/// Mails that describe the next program: its code's address and length are the fourth and fifth.
const PROGRAM_MAILS: usize = 10;

// The mixing buffers, in the order the setup command fills them: left, right and surround of the
// main bus and of the auxiliary A, B and C.
const MAIN: usize = 0;
const AUX_A: usize = 3;
const AUX_C: usize = 9;
const BUFFERS: usize = 12;

/// Fields of a voice block, as places among its 16-bit words.
mod field {
    pub const NEXT: usize = 0;
    pub const RESAMPLER: usize = 4;
    pub const FILTER: usize = 5;
    pub const MIXER_CONTROL: usize = 6;
    pub const RUNNING: usize = 8;
    pub const IS_STREAM: usize = 9;
    /// Pairs of a volume and its change a sample: left and right of each bus, then the surrounds.
    pub const MIXER: usize = 10;
    /// The last sample mixed: the lefts of the four buses, their rights, their surrounds.
    pub const LAST_MIXED: usize = 41;
    pub const ENVELOPE: usize = 53;
    pub const LOOPING: usize = 55;
    pub const FORMAT: usize = 56;
    pub const LOOP_ADDRESS: usize = 57;
    pub const END_ADDRESS: usize = 59;
    pub const ADDRESS: usize = 61;
    pub const ADPCM: usize = 63;
    pub const GAIN: usize = 79;
    pub const SCALE: usize = 80;
    pub const HISTORY: usize = 81;
    pub const RATIO: usize = 83;
    pub const POSITION: usize = 85;
    pub const LAST: usize = 86;
    pub const LOOP_SCALE: usize = 90;
    pub const LOOP_HISTORY: usize = 91;
    pub const LOW_PASS: usize = 93;
    pub const BIQUAD: usize = 97;
    pub const REMOTE: usize = 107;
    pub const REMOTE_CONTROL: usize = 108;
    pub const REMOTE_MIXER: usize = 109;
    pub const REMOTE_LAST_MIXED: usize = 125;
    pub const REMOTE_POSITION: usize = 133;
    pub const REMOTE_LAST: usize = 134;
    pub const REMOTE_FILTER: usize = 138;
    pub const WORDS: usize = 0x140 / 2;
}
use field::*;

/// Whether a program's hash is one of the AX versions this runs.
pub fn is_ax(hash: u32) -> bool {
    VERSIONS.contains(&hash)
}

fn clamp(v: i64) -> i16 {
    v.clamp(i16::MIN as i64, i16::MAX as i64) as i16
}

/// The filter table: 4 filters of 128 phases of 4 coefficients.
fn coefficient(i: usize) -> i64 {
    static TABLE: &[u8; 0x1000] = include_bytes!("ax_coefficients.bin");
    i16::from_be_bytes([TABLE[2 * i], TABLE[2 * i + 1]]) as i64
}

/// Reads guest memory from the physical address the program is given.
#[derive(Clone, Copy)]
struct Ram(Mem);

impl Ram {
    fn at(address: u32) -> u32 {
        0x8000_0000 | address & 0x1FFF_FFFF
    }
    fn byte(self, address: u32) -> u8 {
        let at = Ram::at(address);
        if Mem::is_ram(at, 1) { self.0.r8(at) } else { 0 }
    }
    fn half(self, address: u32) -> u16 {
        let at = Ram::at(address);
        if Mem::is_ram(at, 2) { self.0.r16(at) } else { 0 }
    }
    fn word(self, address: u32) -> u32 {
        let at = Ram::at(address);
        if Mem::is_ram(at, 4) { self.0.r32(at) } else { 0 }
    }
    fn set_half(self, address: u32, value: u16) {
        let at = Ram::at(address);
        if Mem::is_ram(at, 2) {
            self.0.w16(at, value);
        }
    }
    fn set_samples(self, address: u32, samples: &[i32]) {
        for (i, &sample) in samples.iter().enumerate() {
            let at = Ram::at(address + 4 * i as u32);
            if Mem::is_ram(at, 4) {
                self.0.w32(at, sample as u32);
            }
        }
    }
    fn sample(self, address: u32, i: usize) -> i32 {
        self.word(address + 4 * i as u32) as i32
    }
}

struct Voice([u16; WORDS]);

impl Voice {
    fn read(ram: Ram, address: u32) -> Voice {
        Voice(std::array::from_fn(|i| ram.half(address + 2 * i as u32)))
    }
    fn write(&self, ram: Ram, address: u32) {
        for (i, &word) in self.0.iter().enumerate() {
            ram.set_half(address + 2 * i as u32, word);
        }
    }
    fn long(&self, i: usize) -> u32 {
        (self.0[i] as u32) << 16 | self.0[i + 1] as u32
    }
    fn signed(&self, i: usize) -> i16 {
        self.0[i] as i16
    }
}

/// The DSP's sample reader. Addresses count samples of the format: nibbles, bytes or half words.
struct Reader {
    ram: Ram,
    start: u32,
    end: u32,
    address: u32,
    scale: u16,
    history: [i16; 2],
    stopped: bool,
}

impl Reader {
    fn new(ram: Ram, voice: &Voice) -> Reader {
        Reader {
            ram,
            start: voice.long(LOOP_ADDRESS) & 0x3FFF_FFFF,
            end: voice.long(END_ADDRESS) & 0x3FFF_FFFF,
            address: voice.long(ADDRESS) & 0xBFFF_FFFF,
            scale: voice.0[SCALE] & 0x7F,
            history: [voice.signed(HISTORY), voice.signed(HISTORY + 1)],
            stopped: false,
        }
    }

    fn fetch(&self, format: u16) -> i16 {
        let at = self.address;
        match format & 3 {
            0 => {
                let byte = self.ram.byte(at >> 1);
                (if at & 1 != 0 { byte & 0xF } else { byte >> 4 }) as i16
            }
            1 => self.ram.byte(at) as i16,
            2 => self.ram.half(at.wrapping_mul(2)) as i16,
            _ => 0,
        }
    }

    fn next(&mut self, voice: &mut Voice) -> i16 {
        if self.stopped {
            return 0;
        }
        let format = voice.0[FORMAT];
        let raw = self.fetch(format);
        let pair = ADPCM + 2 * (self.scale as usize >> 4 & 7);
        let predicted = |i: usize| voice.signed(pair + i) as i32 * self.history[i] as i32;
        let mut step = 2;
        let value;
        if format >> 2 & 3 == 0 {
            // ADPCM: a header byte, then 14 nibbles.
            let nibble = ((raw as i32 & 0xF) ^ 8) - 8;
            let sum = 0x400i32.wrapping_add(predicted(0)).wrapping_add(predicted(1));
            value = clamp((1i64 << (self.scale & 0xF)) * nibble as i64 + (sum >> 11) as i64);
            self.address = self.address.wrapping_add(1);
            if self.end & 0xF == 0 && self.address == self.end {
                self.address = self.start.wrapping_add(1);
            } else if self.end & 0xF == 1 && self.address == self.end.wrapping_sub(1) {
                self.address = self.start;
            } else if self.address & 15 == 0 {
                self.scale = self.ram.byte((self.address & !15) >> 1) as u16 & 0x7F;
                self.address = self.address.wrapping_add(2);
                step += 2;
            }
        } else {
            let shift = match format >> 4 & 3 {
                1 => 0,
                2 => 16,
                _ => 11,
            };
            let scaled = voice.signed(GAIN) as i32 * raw as i32;
            value = (scaled >> shift).wrapping_add(predicted(0) >> shift).wrapping_add(predicted(1) >> shift) as i16;
            if format >> 2 & 3 != 1 {
                self.address = self.address.wrapping_add(1);
            }
        }
        self.history = [value, self.history[0]];
        if self.address == self.end.wrapping_add(step - 1) {
            self.address = self.start;
            if voice.0[LOOPING] != 0 {
                self.scale = voice.0[LOOP_SCALE] & 0x7F;
                if voice.0[IS_STREAM] != 1 {
                    self.history = [voice.signed(LOOP_HISTORY), voice.signed(LOOP_HISTORY + 1)];
                }
            } else {
                self.stopped = true;
                voice.0[RUNNING] = 0;
            }
        }
        self.address &= 0xBFFF_FFFF;
        value
    }

    fn store(&self, voice: &mut Voice) {
        voice.0[ADDRESS] = (self.address >> 16) as u16;
        voice.0[ADDRESS + 1] = self.address as u16;
        voice.0[HISTORY] = self.history[0] as u16;
        voice.0[HISTORY + 1] = self.history[1] as u16;
        voice.0[SCALE] = self.scale;
    }
}

/// Where a voice keeps the state of a resampler: the last four samples read and the position.
struct Resampler {
    kind: u16,
    filter: usize,
    ratio: u32,
    last: usize,
    position: usize,
}

impl Resampler {
    fn run(&self, voice: &mut Voice, out: &mut [i16], mut input: impl FnMut(&mut Voice) -> i16) {
        if self.kind > 1 {
            out.iter_mut().for_each(|sample| *sample = input(voice));
            let tail = out.len() - 4;
            (0..4).for_each(|i| voice.0[self.last + i] = out[tail + i] as u16);
            return;
        }
        // Oldest first.
        let mut taps: [i16; 4] = std::array::from_fn(|i| voice.signed(self.last + i));
        let mut position = voice.0[self.position] as u32;
        for sample in out {
            position = position.wrapping_add(self.ratio);
            while position >= 0x1_0000 {
                taps = [taps[1], taps[2], taps[3], input(voice)];
                position -= 0x1_0000;
            }
            *sample = if self.kind == 0 {
                let phase = self.filter * 0x200 + (position as usize >> 9) * 4;
                clamp((0..4).map(|i| taps[i] as i64 * coefficient(phase + i)).sum::<i64>() >> 15)
            } else {
                let (from, to) = (taps[0] as i64, taps[1] as i64);
                ((from * (0x1_0000 - position as i64) + to * position as i64) >> 16) as i16
            };
        }
        (0..4).for_each(|i| voice.0[self.last + i] = taps[i] as u16);
        voice.0[self.position] = position as u16;
    }
}

fn low_pass(voice: &mut Voice, at: usize, samples: &mut [i16]) {
    for sample in samples {
        let sum = voice.0[at + 2] as i64 * *sample as i64 + voice.signed(at + 3) as i64 * voice.signed(at + 1) as i64;
        *sample = clamp(sum >> 15);
        voice.0[at + 1] = *sample as u16;
    }
}

/// The filter at `at`: on, the last two inputs, the last two outputs, then its five coefficients.
fn biquad(voice: &mut Voice, at: usize, samples: &mut [i16]) {
    for sample in samples {
        let input = *sample;
        let product = |i: usize| voice.signed(at + 5 + i) as i64 * voice.signed(at + i) as i64;
        let mut sum = (voice.signed(at + 5) as i64 * input as i64 + (1..5).map(product).sum::<i64>()) << 2;
        // The DSP's rounding.
        sum += if sum & 0x1_0000 != 0 { 0x8000 } else { 0x7FFF };
        *sample = clamp(sum >> 16);
        voice.0[at + 2] = voice.0[at + 1];
        voice.0[at + 4] = voice.0[at + 3];
        voice.0[at + 1] = input as u16;
        voice.0[at + 3] = *sample as u16;
    }
}

/// Mixes `samples` into `bus` by the volume at `volume`, which changes as it goes if `ramp`.
fn mix(voice: &mut Voice, bus: &mut [i32], samples: &[i16], volume: usize, last: usize, ramp: bool) {
    let change = if ramp { voice.0[volume + 1] } else { 0 };
    for (out, &sample) in bus.iter_mut().zip(samples) {
        let mixed = clamp((sample as i64 * voice.0[volume] as i64) >> 15);
        *out = out.wrapping_add(mixed as i32);
        voice.0[volume] = voice.0[volume].wrapping_add(change);
        voice.0[last] = mixed as u16;
    }
}

pub struct Ax {
    buffers: [[i32; SAMPLES]; BUFFERS],
    /// The main and the auxiliary signal of each of the four Wii Remotes.
    remotes: [[i32; REMOTE_SAMPLES]; 8],
    main_volume: u16,
    aux_volumes: [u16; 3],
    compressor: u16,
    /// The next mail is the address of a command list.
    list_follows: bool,
    /// The description of the next program, while it arrives.
    program: Option<Vec<u32>>,
    notices: Vec<String>,
}

impl Default for Ax {
    fn default() -> Ax {
        Ax {
            buffers: [[0; SAMPLES]; BUFFERS],
            remotes: [[0; REMOTE_SAMPLES]; 8],
            main_volume: 0x8000,
            aux_volumes: [0x8000; 3],
            compressor: 0,
            list_follows: false,
            program: None,
            notices: Vec::new(),
        }
    }
}

impl Ax {
    pub fn start(&mut self, out: &mut Vec<Mail>) {
        out.push((DSP_INIT, true));
    }

    /// What there is to say of the game's use of the program, since the last call.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Handles one mail from the game; replies go to `out`.
    pub fn handle_mail(&mut self, mail: u32, mem: Mem, out: &mut Vec<Mail>) -> Next {
        if let Some(program) = self.program.as_mut() {
            program.push(mail);
            if program.len() < PROGRAM_MAILS {
                return Next::Stay;
            }
            let (address, length) = (program[3], program[4] & 0xFFFF);
            self.program = None;
            return Next::Switch { address, length };
        }
        if std::mem::take(&mut self.list_follows) {
            self.run_list(Ram(mem), mail);
            out.push((DSP_YIELD, true));
            return Next::Stay;
        }
        match mail {
            _ if mail >> 16 == MAIL_LIST => self.list_follows = true,
            MAIL_RESUME => out.push((DSP_RESUME, true)),
            MAIL_NEW_PROGRAM => self.program = Some(Vec::new()),
            MAIL_RESET => return Next::Reset,
            MAIL_CONTINUE => {}
            _ => self.notices.push(format!("AX: unknown mail {mail:08x}")),
        }
        Next::Stay
    }

    fn run_list(&mut self, ram: Ram, list: u32) {
        let mut at = list;
        let mut half = || {
            at += 2;
            ram.half(at - 2)
        };
        macro_rules! word {
            () => {{
                let high = half() as u32;
                high << 16 | half() as u32
            }};
        }
        // (A list has a few tens of commands: the bound is for one that never ends.)
        for _ in 0..256 {
            match half() {
                0x00 => self.set_up(ram, word!()),
                command @ (0x01 | 0x02) => self.add_to_both(ram, word!(), command == 0x02),
                0x03 => self.add_and_subtract(ram, word!()),
                0x04 => self.run_voices(ram, word!()),
                command @ 0x05..=0x07 => {
                    let volume = half();
                    let (write, read) = (word!(), word!());
                    self.mix_aux(ram, command as usize - 0x05, write, read, volume);
                }
                command @ (0x08 | 0x09) => {
                    let volume = half();
                    let addresses = [word!(), word!(), word!(), word!(), word!(), word!()];
                    self.mix_aux_with_centre(ram, command as usize - 0x08, addresses, volume);
                }
                0x0A => {
                    let (threshold, release) = (half(), half());
                    self.compress(ram, threshold, release, word!());
                }
                command @ (0x0B | 0x0C) => {
                    let volume = half();
                    let (surround, main) = (word!(), word!());
                    self.output(ram, main, surround, volume, command == 0x0C);
                }
                0x0D => {
                    let addresses = [word!(), word!(), word!(), word!()];
                    self.output_remotes(ram, addresses);
                }
                0x0E => return,
                command => {
                    self.notices.push(format!("AX: unknown command {command:04x} in the list at {list:08x}"));
                    return;
                }
            }
        }
    }

    /// Fills each buffer with a line: a start value and its change a sample.
    fn set_up(&mut self, ram: Ram, address: u32) {
        let buffers = self.buffers.iter_mut().map(|b| &mut b[..]).chain(self.remotes.iter_mut().map(|b| &mut b[..]));
        for (k, buffer) in buffers.enumerate() {
            let at = address + 6 * k as u32;
            let (start, change) = (ram.word(at) as i32, ram.half(at + 4) as i16 as i32);
            for (i, sample) in buffer.iter_mut().enumerate() {
                *sample = if start != 0 { start.wrapping_add(change * i as i32) } else { 0 };
            }
        }
    }

    fn add_to_both(&mut self, ram: Ram, address: u32, negated: bool) {
        for i in 0..SAMPLES {
            let sample = ram.sample(address, i);
            let sample = if negated { sample.wrapping_neg() } else { sample };
            for side in 0..2 {
                self.buffers[MAIN + side][i] = self.buffers[MAIN + side][i].wrapping_add(sample);
            }
        }
    }

    fn add_and_subtract(&mut self, ram: Ram, address: u32) {
        for i in 0..SAMPLES {
            self.buffers[MAIN][i] = self.buffers[MAIN][i].wrapping_add(ram.sample(address, i));
            self.buffers[MAIN + 1][i] = self.buffers[MAIN + 1][i].wrapping_sub(ram.sample(address, SAMPLES + i));
        }
    }

    fn run_voices(&mut self, ram: Ram, first: u32) {
        let mut address = first;
        for _ in 0..1024 {
            if address == 0 {
                return;
            }
            let mut voice = Voice::read(ram, address);
            if voice.0[RUNNING] == 1 {
                self.run_voice(ram, &mut voice);
                voice.write(ram, address);
            }
            address = voice.long(NEXT);
        }
    }

    fn run_voice(&mut self, ram: Ram, voice: &mut Voice) {
        let mut samples = [0i16; SAMPLES];
        let mut reader = Reader::new(ram, voice);
        let resampler = Resampler {
            kind: voice.0[RESAMPLER],
            filter: voice.0[FILTER] as usize & 3,
            ratio: voice.long(RATIO),
            last: LAST,
            position: POSITION,
        };
        resampler.run(voice, &mut samples, |voice| reader.next(voice));
        reader.store(voice);

        for sample in &mut samples {
            *sample = clamp((*sample as i64 * voice.0[ENVELOPE] as i64) >> 15);
            voice.0[ENVELOPE] = voice.0[ENVELOPE].wrapping_add(voice.0[ENVELOPE + 1]);
        }
        if voice.0[LOW_PASS] != 0 {
            low_pass(voice, LOW_PASS, &mut samples);
        }
        if voice.0[BIQUAD] != 0 {
            biquad(voice, BIQUAD, &mut samples);
        }

        // Five bits a bus: left, right, both with ramps, surround, surround with a ramp.
        let control = voice.long(MIXER_CONTROL);
        for (bus, shift) in [0, 16, 21, 26].into_iter().enumerate() {
            let on = |bit: u32| control >> (shift + bit) & 1 != 0;
            let buffer = 3 * bus;
            for side in 0..2 {
                if on(side) || on(2) {
                    let side = side as usize;
                    mix(voice, &mut self.buffers[buffer + side], &samples, MIXER + 4 * bus + 2 * side, LAST_MIXED + 4 * side + bus, on(2));
                }
            }
            if on(3) || on(4) {
                mix(voice, &mut self.buffers[buffer + 2], &samples, MIXER + 16 + 2 * bus, LAST_MIXED + 8 + bus, on(4));
            }
        }
        if voice.0[REMOTE] != 0 {
            self.run_remote(voice, &mut samples);
        }
    }

    /// The voice on the Wii Remotes' speakers, at a sixth of the rate.
    fn run_remote(&mut self, voice: &mut Voice, samples: &mut [i16; SAMPLES]) {
        match voice.0[REMOTE_FILTER] {
            0 => {}
            2 => biquad(voice, REMOTE_FILTER, samples),
            _ => low_pass(voice, REMOTE_FILTER, samples),
        }
        let mut slow = [0i16; REMOTE_SAMPLES];
        let mut input = samples.iter();
        let resampler = Resampler { kind: 0, filter: 0, ratio: 0x5_5555, last: REMOTE_LAST, position: REMOTE_POSITION };
        resampler.run(voice, &mut slow, |_| input.next().copied().unwrap_or(0));
        for (i, remote) in self.remotes.iter_mut().enumerate() {
            let on = voice.0[REMOTE_CONTROL] >> (2 * i) & 3;
            if on != 0 {
                mix(voice, remote, &slow, REMOTE_MIXER + 2 * i, REMOTE_LAST_MIXED + 4 * (i & 1) + i / 2, on & 2 != 0);
            }
        }
    }

    /// Adds the `i`th sample that comes back from an effect to a buffer.
    fn add_scaled(&mut self, buffer: usize, i: usize, sample: i32, volume: u16) {
        let scaled = (sample as i64 * volume as i64) >> 15;
        self.buffers[buffer][i] = self.buffers[buffer][i].wrapping_add(scaled as i32);
    }

    /// An auxiliary bus: out to the game's effect, and what the effect gave last into the main bus.
    fn mix_aux(&mut self, ram: Ram, aux: usize, write: u32, read: u32, volume: u16) {
        const LENGTH: u32 = 4 * SAMPLES as u32;
        if write != 0 {
            for k in 0..3 {
                ram.set_samples(write + k as u32 * LENGTH, &self.buffers[AUX_A + 3 * aux + k]);
            }
        }
        let ramp = volume_ramp(&mut self.aux_volumes[aux], volume);
        for k in 0..3 {
            for (i, &volume) in ramp.iter().enumerate() {
                self.add_scaled(MAIN + k, i, ram.sample(read + k as u32 * LENGTH, i), volume);
            }
        }
    }

    /// The same with four channels (left, right, surround and centre), for Dolby Pro Logic II.
    fn mix_aux_with_centre(&mut self, ram: Ram, aux: usize, addresses: [u32; 6], volume: u16) {
        const LENGTH: u32 = 4 * SAMPLES as u32;
        for k in 0..3 {
            ram.set_samples(addresses[0] + k as u32 * LENGTH, &self.buffers[AUX_A + 3 * aux + k]);
        }
        ram.set_samples(addresses[1], &self.buffers[AUX_C + 1 + aux]);
        let ramp = volume_ramp(&mut self.aux_volumes[aux], volume);
        for (k, buffer) in [MAIN, MAIN + 1, MAIN + 2, AUX_C].into_iter().enumerate() {
            for (i, &volume) in ramp.iter().enumerate() {
                self.add_scaled(buffer, i, ram.sample(addresses[2 + k], i), volume);
            }
        }
    }

    fn compress(&mut self, ram: Ram, threshold: u16, release: u16, table: u32) {
        /// Curves for a sound that starts too loud; those that let go follow them.
        const ATTACKS: u32 = 11;
        let loud = self.buffers[MAIN..MAIN + 2].iter().flatten().any(|s| s.unsigned_abs() > threshold as u32);
        let curve = if loud {
            std::mem::replace(&mut self.compressor, release) as u32
        } else if self.compressor > 0 {
            self.compressor -= 1;
            ATTACKS + self.compressor as u32
        } else {
            return;
        };
        for i in 0..SAMPLES {
            let volume = ram.half(table + (curve * SAMPLES as u32 + i as u32) * 2);
            for side in 0..2 {
                let sample = &mut self.buffers[MAIN + side][i];
                *sample = ((*sample as i64 * volume as i64) >> 15) as i32;
            }
        }
    }

    fn output(&mut self, ram: Ram, main: u32, surround: u32, volume: u16, centre: bool) {
        ram.set_samples(surround, &self.buffers[MAIN + 2]);
        if centre {
            ram.set_samples(surround + 4 * SAMPLES as u32, &self.buffers[AUX_C]);
        }
        let ramp = volume_ramp(&mut self.main_volume, volume);
        for (i, &volume) in ramp.iter().enumerate() {
            let scaled = |side: usize| clamp((self.buffers[MAIN + side][i] as i64 * volume as i64) >> 15) as u16;
            // Right first.
            ram.set_half(main + 4 * i as u32, scaled(1));
            ram.set_half(main + 4 * i as u32 + 2, scaled(0));
        }
    }

    fn output_remotes(&mut self, ram: Ram, addresses: [u32; 4]) {
        for (remote, address) in addresses.into_iter().enumerate() {
            for (i, &sample) in self.remotes[2 * remote].iter().enumerate() {
                ram.set_half(address + 2 * i as u32, clamp(sample as i64) as u16);
            }
        }
    }
}

/// The volume of each sample of a frame on the way from the last frame's, which becomes `to`.
fn volume_ramp(last: &mut u16, to: u16) -> [u16; SAMPLES] {
    let from = std::mem::replace(last, to) as f32;
    let step = (to as f32 - from) / SAMPLES as f32;
    let mut volume = from;
    std::array::from_fn(|_| {
        volume += step;
        volume as u16
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: u32 = 0x1000;
    const VOICE: u32 = 0x2000;
    const SOUND: u32 = 0x3000;
    const OUT: u32 = 0x4000;

    fn put(ram: Ram, address: u32, halves: &[u16]) {
        halves.iter().enumerate().for_each(|(i, &half)| ram.set_half(address + 2 * i as u32, half));
    }

    /// Runs a frame with one voice of 16-bit samples, `length` of them of value 1000, on the left.
    fn play(length: u32, looping: bool) -> (Ram, Vec<Mail>) {
        let ram = Ram(Mem::new());
        (0..length).for_each(|i| ram.set_half(SOUND + 2 * i, 1000));
        let mut voice = Voice([0; WORDS]);
        voice.0[RESAMPLER] = 2;
        voice.0[MIXER_CONTROL + 1] = 1;
        voice.0[RUNNING] = 1;
        voice.0[MIXER] = 0x8000;
        voice.0[ENVELOPE] = 0x4000;
        voice.0[LOOPING] = looping as u16;
        voice.0[FORMAT] = 0x0A;
        voice.0[GAIN] = 0x800;
        for (at, value) in [(LOOP_ADDRESS, SOUND / 2), (ADDRESS, SOUND / 2), (END_ADDRESS, SOUND / 2 + length - 1)] {
            voice.0[at] = (value >> 16) as u16;
            voice.0[at + 1] = value as u16;
        }
        voice.write(ram, VOICE);
        // Set up (from zeros), run the voices, output, end.
        put(ram, LIST, &[0x00, 0, 0x7000, 0x04, 0, VOICE as u16, 0x0B, 0x8000, 0, 0x5000, 0, OUT as u16, 0x0E]);
        let (mut ax, mut out) = (Ax::default(), Vec::new());
        ax.start(&mut out);
        ax.handle_mail(0xBABE_0020, ram.0, &mut out);
        ax.handle_mail(LIST, ram.0, &mut out);
        assert!(ax.take_notices().is_empty());
        (ram, out)
    }

    #[test]
    fn a_voice_is_mixed_on_its_side_and_the_game_is_told() {
        let (ram, mails) = play(200, false);
        assert_eq!(mails, [(DSP_INIT, true), (DSP_YIELD, true)]);
        // Half the volume, by the envelope; right first.
        assert_eq!((ram.half(OUT), ram.half(OUT + 2)), (0, 500));
        assert_eq!(ram.half(OUT + 4 * 95 + 2), 500);
        assert_eq!(ram.half(VOICE + 2 * RUNNING as u32), 1);
        assert_eq!(ram.word(VOICE + 2 * ADDRESS as u32), SOUND / 2 + 96);
    }

    #[test]
    fn a_voice_ends_with_its_sound_unless_it_loops() {
        let (ram, _) = play(40, false);
        assert_eq!((ram.half(OUT + 4 * 39 + 2), ram.half(OUT + 4 * 41 + 2)), (500, 0));
        assert_eq!(ram.half(VOICE + 2 * RUNNING as u32), 0);
        let (ram, _) = play(40, true);
        assert_eq!(ram.half(OUT + 4 * 95 + 2), 500);
        assert_eq!(ram.half(VOICE + 2 * RUNNING as u32), 1);
    }
}
