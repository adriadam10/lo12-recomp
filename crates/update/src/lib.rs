//! The program's own update: it asks GitHub for this repository's latest release, and, if the player accepts, downloads
//! it, checks it and puts it in the place of this one. Nothing else of the program looks at the internet by itself.
//!
//! How the files are swapped: an AppImage, by renaming the new one over it (the running one keeps its own file); the
//! folder of the Windows `.zip`, each entry of the new one for the one there, which goes to `update/old` (Windows lets a
//! running program be renamed, not removed). If one fails, all go back. The player's `data` is never touched.

use lo12_fetch::Result;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The latest release that is not a draft nor a beta.
const LATEST: &str = "https://api.github.com/repos/adriadam10/lo12-recomp/releases/latest";
/// Where an update waits, in the folder of what it replaces.
const PLACE: &str = "update";

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Nothing newer, or it is not known.
    None,
    Available,
    /// How much is done, from 0 to 1.
    Downloading(f32),
    Ready,
    Failed(String),
}

/// A release's package for this system.
#[derive(Clone, Debug, PartialEq)]
struct Release {
    version: String,
    url: String,
    sha256: String,
    len: u64,
}

/// What an update replaces.
#[derive(Clone, Debug)]
pub enum Installed {
    AppImage(PathBuf),
    Folder(PathBuf),
}

impl Installed {
    /// The running program, whose package's folder is `folder`.
    pub fn here(folder: &Path) -> Option<Installed> {
        if cfg!(windows) {
            return Some(Installed::Folder(folder.to_path_buf()));
        }
        // (Another AppImage's variables may have been inherited.)
        let own = std::env::var_os("APPDIR").is_some_and(|dir| Path::new(&dir).canonicalize().ok() == folder.canonicalize().ok());
        Some(Installed::AppImage(std::env::var_os("APPIMAGE").filter(|_| own)?.into()))
    }

    fn folder(&self) -> &Path {
        match self {
            Installed::AppImage(file) => file.parent().unwrap_or(Path::new(".")),
            Installed::Folder(folder) => folder,
        }
    }

    /// Hidden beside an AppImage, which may be in a folder with other things.
    fn place(&self) -> PathBuf {
        match self {
            Installed::AppImage(_) => self.folder().join(format!(".lo12-recomp-{PLACE}")),
            Installed::Folder(folder) => folder.join(PLACE),
        }
    }

    fn package(&self) -> &'static str {
        match self {
            Installed::AppImage(_) => "-linux-x86_64.AppImage",
            Installed::Folder(_) => "-windows-x86_64.zip",
        }
    }
}

struct Inner {
    state: State,
    release: Option<Release>,
    writable: bool,
}

/// The look for a newer version, and what the player did about it. Its work is done in threads of its own.
#[derive(Clone)]
pub struct Update {
    installed: Installed,
    inner: Arc<Mutex<Inner>>,
}

impl Update {
    /// Starts looking for a version newer than `version`.
    pub fn look(installed: Installed, version: &str) -> Update {
        // (To try an update before there is a release: tools/update_server.py.)
        Update::look_at(std::env::var("LO12_UPDATE_API").unwrap_or_else(|_| LATEST.into()), installed, version)
    }

    fn look_at(url: String, installed: Installed, version: &str) -> Update {
        let inner = Inner { state: State::None, release: None, writable: false };
        let update = Update { installed, inner: Arc::new(Mutex::new(inner)) };
        let (own, version) = (update.clone(), version.to_string());
        std::thread::spawn(move || {
            // What the last update left.
            let place = own.installed.place();
            let _ = std::fs::remove_dir_all(&place);
            let found = lo12_fetch::text(&url).and_then(|text| latest(&text, own.installed.package()));
            // Without a network there is no news, and that is none for the player.
            let release = match found {
                Ok(release) if newer(&release.version, &version) => release,
                Ok(_) => return,
                Err(e) => return eprintln!("[update] {e}"),
            };
            eprintln!("[update] {} is out", release.version);
            let writable = std::fs::create_dir_all(&place).is_ok();
            let mut inner = own.inner.lock().unwrap();
            (inner.state, inner.release, inner.writable) = (State::Available, Some(release), writable);
        });
        update
    }

    pub fn state(&self) -> State {
        self.inner.lock().unwrap().state.clone()
    }

    /// The newer version, and whether it can be put in place from here.
    pub fn version(&self) -> Option<(String, bool)> {
        let inner = self.inner.lock().unwrap();
        inner.release.as_ref().map(|release| (release.version.clone(), inner.writable))
    }

    /// The player wants it: downloads it.
    pub fn download(&self) {
        let release = {
            let mut inner = self.inner.lock().unwrap();
            let Some(release) = inner.release.clone().filter(|_| inner.writable && matches!(inner.state, State::Available | State::Failed(_))) else { return };
            inner.state = State::Downloading(0.0);
            release
        };
        let own = self.clone();
        std::thread::spawn(move || {
            let progress = |have: u64| own.inner.lock().unwrap().state = State::Downloading(have as f32 / release.len.max(1) as f32);
            let done = own.fetch(&release, &progress);
            own.inner.lock().unwrap().state = match done {
                Ok(()) => State::Ready,
                Err(e) => State::Failed(e.to_string()),
            };
        });
    }

    fn package(&self) -> PathBuf {
        self.installed.place().join("package")
    }

    fn fetch(&self, release: &Release, progress: &dyn Fn(u64)) -> Result<()> {
        std::fs::create_dir_all(self.installed.place())?;
        lo12_fetch::fetch(&release.url, &release.sha256, &self.package(), progress)?;
        match &self.installed {
            Installed::AppImage(_) => make_executable(&self.package()),
            Installed::Folder(_) => unpack(&self.package(), &self.installed.place().join("new")),
        }
    }

    /// Puts the new version in place, after a copy of the player's saves (`saves`, into `backups`). Returns the program to
    /// start in this one's stead.
    pub fn install(&self, program: &Path, saves: &Path, backups: &Path) -> Result<PathBuf> {
        let version = self.version().ok_or("there is no update")?.0;
        if saves.exists() {
            copy(saves, &backups.join(format!("before-{version}")))?;
        }
        let started = match &self.installed {
            Installed::AppImage(file) => std::fs::rename(self.package(), file).map(|()| file.clone())?,
            Installed::Folder(folder) => {
                swap(&self.installed.place().join("new"), folder, &self.installed.place().join("old"))?;
                program.to_path_buf()
            }
        };
        eprintln!("[update] {version} is in place");
        Ok(started)
    }

    pub fn failed(&self, why: String) {
        self.inner.lock().unwrap().state = State::Failed(why);
    }
}

/// The version and the package whose name ends in `package`, from GitHub's answer.
fn latest(text: &str, package: &str) -> Result<Release> {
    let release: serde_json::Value = serde_json::from_str(text)?;
    let version = release["tag_name"].as_str().ok_or("the release has no tag")?.trim_start_matches('v').to_string();
    let assets = release["assets"].as_array().ok_or("the release has no files")?;
    let asset = assets.iter().find(|a| a["name"].as_str().is_some_and(|name| name.ends_with(package)));
    let asset = asset.ok_or_else(|| format!("{version} has no package for this system"))?;
    let sha256 = asset["digest"].as_str().and_then(|digest| digest.strip_prefix("sha256:")).ok_or("the package has no SHA-256")?;
    let url = asset["browser_download_url"].as_str().ok_or("the package has no address")?;
    Ok(Release { version, url: url.into(), sha256: sha256.into(), len: asset["size"].as_u64().unwrap_or(0) })
}

/// Whether the version `new` comes after `old`: both like `1.2.3`.
fn newer(new: &str, old: &str) -> bool {
    let numbers = |version: &str| version.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((numbers(new), numbers(old)), (Some(new), Some(old)) if new > old)
}

/// Puts each entry of `new` in `folder`; those in its place go to `old`. If one cannot, all is left as it was.
fn swap(new: &Path, folder: &Path, old: &Path) -> Result<()> {
    std::fs::create_dir_all(old)?;
    let names = std::fs::read_dir(new)?.map(|entry| Ok(entry?.file_name())).collect::<std::io::Result<Vec<_>>>()?;
    if names.is_empty() {
        return Err("the new package is empty".into());
    }
    // What was moved, from where to where.
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut rename = |from: PathBuf, to: PathBuf| std::fs::rename(&from, &to).map(|()| moved.push((from, to)));
    let done = names.iter().try_for_each(|name| {
        let place = folder.join(name);
        if place.exists() {
            rename(place.clone(), old.join(name))?;
        }
        rename(new.join(name), place)
    });
    if let Err(e) = done {
        for (from, to) in moved.iter().rev() {
            let _ = std::fs::rename(to, from);
        }
        return Err(e.into());
    }
    Ok(())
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

#[cfg(unix)]
fn make_executable(file: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))?)
}

#[cfg(windows)]
fn make_executable(_: &Path) -> Result<()> {
    Ok(())
}

/// Takes a `.zip` out into `folder`, without the one folder it has at the top.
#[cfg(windows)]
fn unpack(package: &Path, folder: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(package)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let path = entry.enclosed_name().ok_or("the package has a file outside its folder")?;
        let path = folder.join(path.components().skip(1).collect::<PathBuf>());
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        std::fs::create_dir_all(path.parent().ok_or("a file with no folder")?)?;
        std::io::copy(&mut entry, &mut std::fs::File::create(&path)?)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn unpack(_: &Path, _: &Path) -> Result<()> {
    Err("only the Windows package is a folder".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_later_version_is_news() {
        assert!(newer("0.2.0", "0.1.9") && newer("0.10.0", "0.9.0") && newer("1.0.1", "1.0"));
        assert!(!newer("0.1.0", "0.1.0") && !newer("0.1.0", "0.2.0") && !newer("beta", "0.1.0"));
    }

    #[test]
    fn the_package_of_this_system_is_chosen() {
        let text = r#"{"tag_name": "v0.2.0", "assets": [
            {"name": "lo12-recomp-0.2.0-windows-x86_64.zip", "browser_download_url": "https://a/w", "digest": "sha256:aa", "size": 5},
            {"name": "lo12-recomp-0.2.0-linux-x86_64.AppImage", "browser_download_url": "https://a/l", "digest": "sha256:bb", "size": 6}]}"#;
        let found = latest(text, "-linux-x86_64.AppImage").unwrap();
        assert_eq!(found, Release { version: "0.2.0".into(), url: "https://a/l".into(), sha256: "bb".into(), len: 6 });
        assert!(latest(text, "-macos.zip").is_err());
        assert!(latest(r#"{"message": "Not Found"}"#, ".zip").is_err());
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lo12-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn write(file: PathBuf, text: &str) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    #[test]
    fn the_new_files_take_the_place_of_the_old_and_the_data_stays() {
        let root = folder("swap");
        let (new, old) = (root.join("update/new"), root.join("update/old"));
        write(root.join("game.exe"), "old");
        write(root.join("data/save"), "mine");
        write(new.join("game.exe"), "new");
        write(new.join("more.dll"), "new");
        swap(&new, &root, &old).unwrap();
        let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        assert_eq!((read("game.exe"), read("more.dll"), read("data/save"), read("update/old/game.exe")), ("new".into(), "new".into(), "mine".into(), "old".into()));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Serves the release's description and its package on this machine.
    fn serve(package: &'static str, sha256: &'static str) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let release = format!(
            r#"{{"tag_name": "v0.2.0", "assets": [{{"name": "a-linux-x86_64.AppImage", "browser_download_url": "{address}/package",
                "digest": "sha256:{sha256}", "size": {}}}]}}"#,
            package.len()
        );
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap()).lines().map(|line| line.unwrap()).take_while(|l| !l.is_empty()).collect();
                let body = if lines[0].contains("/package") { package } else { &release };
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        format!("{address}/latest")
    }

    fn wait(update: &Update, done: impl Fn(&State) -> bool) {
        for _ in 0..500 {
            if done(&update.state()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("still {:?}", update.state());
    }

    #[test]
    fn an_appimage_is_replaced_after_a_copy_of_the_saves() {
        // sha256sum of "new"
        let url = serve("new", "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437");
        let root = folder("appimage");
        let image = root.join("lo12.AppImage");
        write(image.clone(), "old");
        write(root.join("nand/title/save"), "mine");

        let update = Update::look_at(url.clone(), Installed::AppImage(image.clone()), "0.1.0");
        wait(&update, |state| *state == State::Available);
        assert_eq!(update.version(), Some(("0.2.0".into(), true)));
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "old", "nothing changes until the player accepts");
        update.download();
        wait(&update, |state| !matches!(state, State::Downloading(_)));
        assert_eq!(update.state(), State::Ready);
        let started = update.install(Path::new("unused"), &root.join("nand"), &root.join("backups")).unwrap();
        assert_eq!((started, std::fs::read_to_string(&image).unwrap()), (image.clone(), "new".into()));
        assert_eq!(std::fs::read_to_string(root.join("backups/before-0.2.0/title/save")).unwrap(), "mine");

        // The new one finds nothing newer, and clears what is left.
        let update = Update::look_at(url, Installed::AppImage(image), "0.2.0");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!((update.state(), root.join(".lo12-recomp-update").exists()), (State::None, false));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_damaged_package_is_not_put_in_place() {
        let root = folder("damaged");
        let image = root.join("lo12.AppImage");
        write(image.clone(), "old");
        let update = Update::look_at(serve("other", "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437"), Installed::AppImage(image.clone()), "0.1.0");
        wait(&update, |state| *state == State::Available);
        update.download();
        wait(&update, |state| matches!(state, State::Failed(_)));
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "old");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn if_one_file_cannot_be_replaced_all_stay() {
        let root = folder("back");
        let (new, old) = (root.join("update/new"), root.join("update/old"));
        for name in ["a.dll", "b.dll", "game.exe"] {
            write(root.join(name), "old");
            write(new.join(name), "new");
        }
        // Nothing can be renamed over a folder that is not empty.
        write(old.join("b.dll/in the way"), "");
        assert!(swap(&new, &root, &old).is_err());
        for name in ["a.dll", "b.dll", "game.exe"] {
            assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(), "old");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
