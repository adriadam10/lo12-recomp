//! Where the program keeps the player's things, and where its messages go.

use recomp_update::{Installed, Source};
use std::fs::File;
use std::path::{Path, PathBuf};

/// The release it is, set by packaging/build.sh; a developer's build is none.
pub const VERSION: Option<&str> = option_env!("LO12_VERSION");

/// What an update of the program would replace: nothing if it is not a release's package, or if RecompLauncher, which
/// brings the updates itself, opened it.
pub fn updatable() -> Option<Installed> {
    if VERSION.is_none() || std::env::var_os("RECOMPLAUNCHER").is_some() {
        return None;
    }
    let folder = package()?;
    if cfg!(windows) { Some(Installed::Folder(folder)) } else { Installed::running_appimage(&folder, "lo12-recomp") }
}

/// Where the program's releases are.
pub fn releases() -> Source {
    let package = if cfg!(windows) { "-windows-x86_64.zip" } else { "-linux-x86_64.AppImage" };
    Source { repo: "adriadam10/lo12-recomp".into(), package: package.into(), cache: None }
}

/// The folder the program is in, if it came in a package: those have `recomplauncher.json` beside it.
fn package() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
    folder.join("recomplauncher.json").exists().then_some(folder)
}

/// `recomplauncher.json`: beside the program, or in the source tree.
pub fn manifest() -> PathBuf {
    let folder = package().unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into());
    folder.join("recomplauncher.json")
}

/// The data folder when none is said: `data` for a developer, and from a package the system's place for the programs'
/// data, which stays when the player moves or replaces the program.
pub fn data() -> PathBuf {
    if package().is_none() {
        return "data".into();
    }
    let (set, usual) = if cfg!(windows) { ("LOCALAPPDATA", "AppData/Local") } else { ("XDG_DATA_HOME", ".local/share") };
    let set = std::env::var_os(set).map(PathBuf::from).filter(|path| path.is_absolute());
    set.or_else(|| Some(std::env::home_dir()?.join(usual))).unwrap_or_default().join("lo12-recomp")
}

/// From a package nobody sees the messages: they go to a file in `logs`, with the last run's beside it.
pub fn log_to(logs: &Path) -> std::io::Result<()> {
    if package().is_none() {
        return Ok(());
    }
    std::fs::create_dir_all(logs)?;
    let file = logs.join("game.log");
    if file.exists() {
        std::fs::rename(&file, logs.join("game-before.log"))?;
    }
    redirect(File::create(file)?)
}

#[cfg(unix)]
fn redirect(file: File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: both are open files of this process.
    if unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn redirect(file: File) -> std::io::Result<()> {
    use std::os::windows::io::IntoRawHandle;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    // SAFETY: the handle is open, and stays so: nothing closes it.
    if unsafe { SetStdHandle(STD_ERROR_HANDLE, file.into_raw_handle()) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
