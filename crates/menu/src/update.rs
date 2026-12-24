//! What the launcher's screens (cpp/update.cpp) ask of the program's own update (`lo12_update`).

use lo12_update::{State, Update};
use std::ffi::{c_char, c_int};
use std::path::PathBuf;
use std::sync::OnceLock;

/// What an update needs to be put in place.
pub struct News {
    pub update: Update,
    /// The player's saves, copied to `backups` before.
    pub saves: PathBuf,
    pub backups: PathBuf,
}

static NEWS: OnceLock<News> = OnceLock::new();

/// The launcher shows what `news` finds. Before it opens.
pub fn show(news: News) {
    let _ = NEWS.set(news);
}

/// Copies `text` into `out`, cut to its `size` bytes with the closing zero.
fn put(text: &str, out: *mut c_char, size: usize) {
    let len = text.floor_char_boundary(size - 1);
    // SAFETY: the caller's buffer has `size` bytes, and `len` is less.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr().cast(), out, len);
        *out.add(len) = 0;
    }
}

/// The step the update is at (cpp/update.cpp), the newer version, why it failed, how much is downloaded and whether it
/// can be put in place.
#[unsafe(no_mangle)]
extern "C" fn lo12_update_state(version: *mut c_char, error: *mut c_char, size: usize, done: &mut f32, writable: &mut bool) -> c_int {
    let Some((News { update, .. }, (newer, can))) = NEWS.get().and_then(|news| Some((news, news.update.version()?))) else { return 0 };
    put(&newer, version, size);
    *writable = can;
    match update.state() {
        State::None => 0,
        State::Available => 1,
        State::Downloading(far) => {
            *done = far;
            2
        }
        State::Ready => 3,
        State::Failed(why) => {
            put(&why, error, size);
            4
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn lo12_update_download() {
    if let Some(news) = NEWS.get() {
        news.update.download();
    }
}

/// Puts it in place and starts it; it returns only if that failed.
#[unsafe(no_mangle)]
extern "C" fn lo12_update_install() {
    let Some(news) = NEWS.get() else { return };
    let started = std::env::current_exe()
        .map_err(Into::into)
        .and_then(|program| news.update.install(&program, &news.saves, &news.backups))
        .and_then(|program| Ok(std::process::Command::new(program).args(std::env::args_os().skip(1)).spawn()?));
    match started {
        Ok(_) => std::process::exit(0),
        Err(e) => news.update.failed(e.to_string()),
    }
}
