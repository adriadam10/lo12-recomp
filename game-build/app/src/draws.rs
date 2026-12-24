//! Development aid: what one picture of the game is drawn with, for the order `draws FOLDER` (ctl.rs).
//!
//! `draws.txt` has each draw: where it is, its textures, and the registers that say how they are combined (the TEV's:
//! the general mode 0x00, the texture order 0x28, the operations 0xC0-0xDF, the constants' choice 0xF6-0xFD, and its
//! colours). Each texture is `ID.pam`, which ImageMagick reads; one that ends in `copy` was made by the game from its
//! own picture, and is not written. `tools/live.sh` keeps the textures: without orders, nothing is kept.

use sb4_hw::gx::vertex::VERTEX_SIZE;
use sb4_hw::gx::frame::{Command, Draw, Frame, extra};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct Texture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[derive(Default)]
pub struct Watch(HashMap<u64, Texture>);

static WANTED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Of the next picture, into `folder`.
pub fn ask(folder: PathBuf) {
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder);
}

impl Watch {
    pub fn frame(&mut self, frame: &Frame) {
        for id in &frame.evictions {
            self.0.remove(id);
        }
        for t in &frame.uploads {
            let first = t.rgba[..(t.width * t.height * 4) as usize].to_vec();
            self.0.insert(t.id, Texture { width: t.width, height: t.height, rgba: first });
        }
        if frame.commands.iter().any(|c| matches!(c, Command::Draw(_)))
            && let Some(folder) = WANTED.lock().unwrap_or_else(|e| e.into_inner()).take()
        {
            match self.write(frame, &folder) {
                Ok(draws) => eprintln!("ctl: {draws} draws written to {}", folder.display()),
                Err(e) => eprintln!("ctl: failed draws {}: {e}", folder.display()),
            }
        }
    }

    fn write(&self, frame: &Frame, folder: &Path) -> std::io::Result<usize> {
        std::fs::create_dir_all(folder)?;
        let (mut text, mut draws) = (String::new(), 0);
        for command in &frame.commands {
            let Command::Draw(draw) = command else {
                let _ = writeln!(text, "-- {command:?}");
                continue;
            };
            let _ = writeln!(text, "{draws}: {}", describe(frame, draw));
            draws += 1;
            for bound in draw.textures.iter().filter(|t| t.id != 0) {
                let Some(t) = self.0.get(&bound.id) else { continue };
                let file = folder.join(format!("{:x}.pam", bound.id));
                if !file.exists() {
                    let mut pam = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", t.width, t.height).into_bytes();
                    pam.extend_from_slice(&t.rgba);
                    std::fs::write(file, pam)?;
                }
            }
        }
        std::fs::write(folder.join("draws.txt"), text)?;
        Ok(draws)
    }
}

fn describe(frame: &Frame, draw: &Draw) -> String {
    let mut out = format!("{:?} {} indices, state {:?}", draw.topology, draw.index_count, draw.state);
    if draw.geometry == 0 {
        // The box around its corners as the game gives them, before its matrices, and the first one's colours.
        let indices = &frame.indices[draw.first_index as usize..(draw.first_index + draw.index_count) as usize];
        let float = |vertex: u32, at: usize| {
            let start = vertex as usize * VERTEX_SIZE + at;
            f32::from_ne_bytes(frame.vertices[start..start + 4].try_into().unwrap())
        };
        let around = |axis: usize| indices.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(float(v, 4 * axis)), b.max(float(v, 4 * axis))));
        if let Some(&first) = indices.first() {
            let colours = &frame.vertices[first as usize * VERTEX_SIZE + 48..][..8];
            let _ = write!(out, "\n   x {:?} y {:?} colours {colours:?}", around(0), around(1));
        }
    }
    let ids: Vec<_> = draw.textures.iter().map(|t| if t.id >> 63 != 0 { format!("{:x}copy", t.id << 1 >> 1) } else { format!("{:x}", t.id) }).collect();
    let matrix = &frame.consts[draw.blocks.matrices as usize..][..12];
    let _ = write!(out, "\n   textures {ids:?}\n   first matrix {:?}", matrix.iter().map(|&w| f32::from_bits(w)).collect::<Vec<_>>());
    let bp = &frame.consts[draw.blocks.bp as usize..][..256];
    let _ = write!(out, "\n   general {:06x} order {:06x?} alpha test {:06x}", bp[0], &bp[0x28..0x30], bp[0xF3]);
    let stages = ((bp[0] >> 10) & 15) as usize + 1;
    for stage in 0..stages {
        let _ = write!(out, "\n   stage {stage}: colour {:06x} alpha {:06x} indirect {:06x}", bp[0xC0 + 2 * stage], bp[0xC1 + 2 * stage], bp[0x10 + stage]);
    }
    let more = &frame.consts[draw.blocks.extra as usize..][..extra::SIZE];
    let _ = write!(out, "\n   constants' choice {:06x?}\n   colours {:?} constants {:?}", &bp[0xF6..0xFE], &more[extra::COLORS..extra::KONST].iter().map(|&w| w as i32).collect::<Vec<_>>(), &more[extra::KONST..extra::SIZE].iter().map(|&w| w as i32).collect::<Vec<_>>());
    out
}
