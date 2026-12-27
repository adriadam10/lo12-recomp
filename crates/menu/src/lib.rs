//! The window the program opens with: Play, the settings and the first set-up from the player's own copy.
//!
//! The screens are recomp-menu's (`third_party/recomp-menu`); `cpp/` gives them this game's words and looks. The
//! settings are those of `recomplauncher.json`, kept in a `key=value` file that [`Settings`] reads.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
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

/// The language the player's system is in, as its two letters or as `LANG` gives it; empty if it does not say.
pub fn system_language() -> String {
    unsafe extern "C" {
        fn lo12_system_language(code: *mut c_char, size: usize);
    }
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()));
    set.unwrap_or_else(|| {
        let mut code = [0u8; 16];
        // SAFETY: it writes a string that ends within the size it is given.
        unsafe { lo12_system_language(code.as_mut_ptr().cast(), code.len()) };
        CStr::from_bytes_until_nul(&code).map(|code| code.to_string_lossy().into_owned()).unwrap_or_default()
    })
}

/// The folders of the player's mods that are on, the first winning where two change the same (the launcher's page "Mods").
pub fn mods(data: &Path) -> Result<Vec<PathBuf>, String> {
    unsafe extern "C" {
        fn lo12_mods(data: *const c_char, each: extern "C" fn(*mut c_void, *const c_char), to: *mut c_void);
    }
    extern "C" fn each(to: *mut c_void, path: *const c_char) {
        // SAFETY: `to` is the list below, and `path` a string that lives until this returns.
        let (to, path) = unsafe { (&mut *to.cast::<Vec<PathBuf>>(), CStr::from_ptr(path)) };
        to.push(PathBuf::from(path.to_string_lossy().into_owned()));
    }
    let data = text(data)?;
    let mut found: Vec<PathBuf> = Vec::new();
    // SAFETY: it calls `each` only before it returns.
    unsafe { lo12_mods(data.as_ptr(), each, (&raw mut found).cast()) };
    Ok(found)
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
