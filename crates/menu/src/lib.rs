//! The window the program opens with: Play, the settings and the first set-up from the player's own copy.
//!
//! The screens are recomp-menu's (`third_party/recomp-menu`); `cpp/` gives them this game's words and looks. The
//! settings are those of `recomplauncher.json`, kept in a `key=value` file that [`Settings`] reads.

use std::ffi::{CString, c_char, c_int};
use std::path::{Path, PathBuf};

pub mod pause;
mod settings;
pub mod update;
pub use settings::Settings;

/// What the player did in the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Play,
    Quit,
}

pub struct Launcher {
    /// `recomplauncher.json`.
    pub manifest: PathBuf,
    /// The settings file.
    pub settings: PathBuf,
    /// The data folder, and in it the extracted copy's, the library with the game's code, and the logs' folder.
    pub data: PathBuf,
    pub game: PathBuf,
    pub code: PathBuf,
    pub logs: PathBuf,
    /// No home: only the set-up if it is needed, and then the game (from another launcher).
    pub straight: bool,
}

unsafe extern "C" {
    fn lo12_launch(
        manifest: *const c_char,
        settings: *const c_char,
        data: *const c_char,
        game: *const c_char,
        code: *const c_char,
        logs: *const c_char,
        program: *const c_char,
        straight: bool,
    ) -> c_int;
}

fn text(path: &Path) -> Result<CString, String> {
    CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| format!("{} has a zero byte", path.display()))
}

impl Launcher {
    /// Shows the launcher until the player plays or leaves. The set-up is this same program with
    /// `--prepare COPY`, which prints `progress <0-1> <text>` and `wrong-input <id> <why>`.
    pub fn run(&self) -> Result<Leave, String> {
        let program = std::env::current_exe().map_err(|e| format!("where the program is: {e}"))?;
        let (manifest, settings, data, game) = (text(&self.manifest)?, text(&self.settings)?, text(&self.data)?, text(&self.game)?);
        let (code, logs, program) = (text(&self.code)?, text(&self.logs)?, text(&program)?);
        // SAFETY: the strings live until the call returns, and it keeps none of them.
        let left = unsafe {
            lo12_launch(
                manifest.as_ptr(),
                settings.as_ptr(),
                data.as_ptr(),
                game.as_ptr(),
                code.as_ptr(),
                logs.as_ptr(),
                program.as_ptr(),
                self.straight,
            )
        };
        match left {
            0 => Ok(Leave::Play),
            1 => Ok(Leave::Quit),
            _ => Err("the launcher's window cannot be opened (see the log)".into()),
        }
    }
}
