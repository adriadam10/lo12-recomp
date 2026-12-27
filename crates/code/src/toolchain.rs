//! The Rust compiler that compiles the game's code: downloaded from Rust's own site as the game is prepared, always the
//! same version, checked against the sums written here, and removed when it is done.

use crate::compile::{TARGET, Toolchain};
use crate::Result;
use liblzma::read::XzDecoder;
use std::fs::File;
use std::io::BufReader;
use std::path::{Component, Path, PathBuf};

const SITE: &str = "https://static.rust-lang.org/dist";
const VERSION: &str = "1.100.1";

/// A part of the compiler: its name, the length of its file and its SHA-256, which Rust's site has beside it.
struct Part(&'static str, u64, &'static str);

const PARTS: &[Part] = if cfg!(windows) {
    &[
        Part("rustc", 104_204_148, "d22d212fae56034ed225dc690816add8c5c66e79ef9b1bf2099487abec7a7e35"),
        Part("rust-std", 28_129_876, "3a0f58898d137dd68c8cfc3533989914420d7f4135cde62fbefec2d9a83058d6"),
        Part("rust-mingw", 5_486_912, "57952de9d26e918229a67875aac81729e18932592af6c21a2de1224594da63a6"),
    ]
} else {
    &[
        Part("rustc", 84_930_740, "e8e8f0a79da23a7526aea34f2da59e96ea8f51e4ef5e5a3831f71f41e63a495e"),
        Part("rust-std", 31_378_852, "27c6ff8ce7d6a968dc98c74e0c214a92a1e7b61d7c2b027189040bc649a4bdc1"),
    ]
};

/// The compiler in `folder`, downloaded if it is not there. `progress` is told how much is done, from 0 to 1.
pub fn get(folder: &Path, progress: &dyn Fn(f32)) -> Result<Toolchain> {
    let sysroot = folder.join(format!("rust-{VERSION}"));
    if !sysroot.exists() {
        let partial = folder.join("rust-partial");
        std::fs::create_dir_all(&partial)?;
        let total: u64 = PARTS.iter().map(|part| part.1).sum();
        let mut before = 0;
        for Part(name, len, sha256) in PARTS {
            let name = format!("{name}-{VERSION}-{TARGET}.tar.xz");
            let file = folder.join(&name);
            if !file.exists() {
                recomp_update::net::download(&format!("{SITE}/{name}"), sha256, &file, &|have| progress((before + have) as f32 / total as f32))?;
            }
            before += len;
            unpack(&file, &partial)?;
            std::fs::remove_file(&file)?;
        }
        std::fs::rename(&partial, &sysroot)?;
    }
    Ok(Toolchain { sysroot, version: format!("rustc {VERSION}"), wrapper: None })
}

/// Removes what [`get`] left in `folder`.
pub fn remove(folder: &Path) -> Result<()> {
    let sysroot = folder.join(format!("rust-{VERSION}"));
    if sysroot.exists() {
        std::fs::remove_dir_all(sysroot)?;
    }
    Ok(())
}

/// Takes the files of one part out into `folder`, as Rust's installer would: without the two folders they are in.
fn unpack(archive: &Path, folder: &Path) -> Result<()> {
    let mut archive = tar::Archive::new(XzDecoder::new(BufReader::with_capacity(1 << 20, File::open(archive)?)));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let Some(path) = installed(&entry.path()?) else { continue };
        let path = folder.join(path);
        if entry.header().entry_type().is_dir() {
            std::fs::create_dir_all(&path)?;
        } else {
            std::fs::create_dir_all(path.parent().ok_or("a file with no folder")?)?;
            entry.unpack(&path)?;
        }
    }
    Ok(())
}

/// Where a file of the archive goes, if it is one the compiler needs.
fn installed(path: &Path) -> Option<PathBuf> {
    let inside: PathBuf = path.components().skip(2).collect();
    let plain = inside.components().all(|c| matches!(c, Component::Normal(_)));
    let first = inside.components().next()?;
    (plain && ["bin", "lib"].iter().any(|kept| first.as_os_str() == *kept)).then_some(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_compiler_is_installed_and_inside_the_folder() {
        assert_eq!(installed("rustc-1-x/rustc/bin/rustc".as_ref()), Some("bin/rustc".into()));
        assert_eq!(installed("rustc-1-x/rustc/share/doc/a.html".as_ref()), None);
        assert_eq!(installed("rustc-1-x/rustc/manifest.in".as_ref()), None);
        assert_eq!(installed("rustc-1-x/rustc/lib/../../a".as_ref()), None);
        assert_eq!(installed("rustc-1-x/install.sh".as_ref()), None);
    }
}
