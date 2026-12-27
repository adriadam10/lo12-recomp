//! What the launcher's screens (cpp/update.cpp) ask of the program's own update (`recomp_update`).

use recomp_update::{State, Update};
use std::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};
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

/// The step the update is at (`rmenu::UpdateState::Step`), the newer version, why it failed, how much is downloaded and
/// whether it can be put in place.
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

/// Puts it in place, after a copy of the saves, and starts it; it returns only if that failed.
#[unsafe(no_mangle)]
extern "C" fn lo12_update_install() {
    let Some(news) = NEWS.get() else { return };
    match install(news) {
        Ok(_) => std::process::exit(0),
        Err(e) => news.update.failed(e.to_string()),
    }
}

fn install(News { update, saves, backups }: &News) -> recomp_update::Result<std::process::Child> {
    let program = update.program()?;
    let version = update.version().ok_or("there is no update")?.0;
    if saves.exists() {
        copy(saves, &backups.join(format!("before-{version}")))?;
    }
    update.install(None)?;
    Ok(std::process::Command::new(program).args(std::env::args_os().skip(1)).spawn()?)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_saves_are_copied_with_their_folders() {
        let root = std::env::temp_dir().join(format!("lo12-saves-{}", std::process::id()));
        std::fs::create_dir_all(root.join("nand/title")).unwrap();
        std::fs::write(root.join("nand/title/save"), "mine").unwrap();
        super::copy(&root.join("nand"), &root.join("backups/before-1")).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("backups/before-1/title/save")).unwrap(), "mine");
        std::fs::remove_dir_all(root).unwrap();
    }
}
