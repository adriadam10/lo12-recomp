//! The first set-up, `--prepare COPY`: takes the game's files out of the player's own disc image and makes the library
//! with its code (`lo12_code`). With an empty COPY, only the library, from the files already there: after an update, or,
//! with `--again`, even if it is there.
//!
//! It prints what recomp-menu's launcher and RecompLauncher read: `progress <0-1> <text>` and
//! `wrong-input <id> <why>`. An image whose data is encrypted (WBFS, ISO, CISO) needs the Wii's common key, which this
//! program does not carry: the player puts it in `common-key.bin`, in the data folder.

use lo12_code::versions::Version;
use lo12_code::{library, profile, stamp, translate::translate};
use wii_disc::{DiscHeader, Error, extract_opened, load_key_file, open_image};
use wii_library::{compile, compile::Toolchain, toolchain};
use std::ops::Range;
use std::path::Path;
use std::sync::Mutex;

/// How much of the bar each step takes, about what it takes in time.
const COPYING: Range<f32> = 0.0..0.08;
const TRANSLATING: Range<f32> = 0.08..0.12;
const FETCHING: Range<f32> = 0.12..0.2;
const COMPILING: Range<f32> = 0.2..1.0;

pub fn run(copy: &Path, game: &Path, data: &Path, again: bool) -> Result<(), String> {
    let folder = data.join("code");
    if !copy.as_os_str().is_empty() {
        extract(copy, game, &folder, &data.join("common-key.bin"))?;
    }
    if again && library(&folder).exists() {
        std::fs::remove_file(library(&folder)).map_err(|e| e.to_string())?;
    }
    make_code(game, &folder).map_err(|e| e.to_string())
}

/// Prints how far a step is, once for each hundredth of the whole.
struct Progress {
    step: Range<f32>,
    text: &'static str,
    said: Mutex<Option<u32>>,
}

impl Progress {
    fn new(step: Range<f32>, text: &'static str) -> Progress {
        let progress = Progress { step, text, said: Mutex::new(None) };
        progress.at(0.0);
        progress
    }

    fn at(&self, done: f32) {
        let whole = self.step.start + (self.step.end - self.step.start) * done.clamp(0.0, 1.0);
        let hundredth = (whole * 100.0).round() as u32;
        let mut said = self.said.lock().unwrap();
        if said.is_none_or(|before| hundredth > before) {
            *said = Some(hundredth);
            println!("progress {:.2} {}", hundredth as f32 / 100.0, self.text);
        }
    }
}

fn extract(copy: &Path, game: &Path, code: &Path, key: &Path) -> Result<(), String> {
    println!("progress 0 Reading your copy");
    let mut image = open_image(copy).map_err(|e| wrong(&e.to_string()))?;
    let header = DiscHeader::read(image.as_mut()).map_err(|e| wrong(&e.to_string()))?;
    let version = Version::of(&header.game_id).map_err(|e| wrong(&format!("{}: {e}", header.title)))?;
    let key = key.exists().then(|| load_key_file(key)).transpose().map_err(|e| e.to_string())?;
    // The library of a version with other code, made or half made: before that version's files go, so that no stop leaves
    // it with this one's.
    if code.exists() && !Version::of_copy(game).is_ok_and(|before| before.same_code(version)) {
        std::fs::remove_dir_all(code).map_err(|e| format!("{}: {e}", code.display()))?;
    }
    let progress = Progress::new(COPYING, "Copying the game's files");
    let done = extract_opened(image.as_mut(), key.as_ref(), game, |done, total, _| {
        progress.at(done as f32 / total.max(1) as f32);
        Ok(())
    });
    match done {
        Ok(_) => Ok(()),
        Err(Error::Key(why)) => Err(wrong(&format!("{why}: put it in common-key.bin, in the data folder, or use an .rvz, which needs none"))),
        Err(e) => Err(e.to_string()),
    }
}

/// Makes the library with the game's code, if this version of the program has not made it yet.
fn make_code(game: &Path, folder: &Path) -> lo12_code::Result<()> {
    let library = library(folder);
    if !library.exists() {
        let source = folder.join("source");
        let translating = Progress::new(TRANSLATING, "Translating the game's code");
        translate(game, &source)?;
        translating.at(1.0);
        // The player's own compiler, if there is one; if there is not, or it cannot, one just for this.
        let own = Toolchain::installed().is_some_and(|own| {
            eprintln!("[prepare] {}, in {}", own.version, own.sysroot.display());
            compile_with(&own, &source, folder).inspect_err(|e| eprintln!("[prepare] it could not: {e}")).is_ok()
        });
        if !own {
            let fetching = Progress::new(FETCHING, "Downloading the Rust compiler");
            let fetched = toolchain::get(folder, &|done| fetching.at(done))?;
            compile_with(&fetched, &source, folder)?;
            toolchain::remove(folder)?;
        }
        std::fs::remove_dir_all(&source)?;
    }
    // What other versions of the program left.
    for entry in std::fs::read_dir(folder)?.flatten() {
        if entry.path() != library {
            let removed = if entry.path().is_dir() { std::fs::remove_dir_all(entry.path()) } else { std::fs::remove_file(entry.path()) };
            removed?;
        }
    }
    println!("progress 1 Ready");
    Ok(())
}

fn compile_with(toolchain: &Toolchain, source: &Path, folder: &Path) -> lo12_code::Result<()> {
    let compiling = Progress::new(COMPILING, "Compiling the game's code");
    let toolchain = Toolchain { profile: Some(profile(folder)?), ..toolchain.clone() };
    compile::compile(&toolchain, stamp(), source, folder, compile::jobs(), &|done| compiling.at(done)).map(drop)
}

/// Tells the launcher that the copy is not the one it needs.
fn wrong(why: &str) -> String {
    println!("wrong-input game {why}");
    why.to_string()
}
