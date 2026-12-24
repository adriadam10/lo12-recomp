//! Compiles the translated source and links it into one library, with nothing but the Rust compiler and the linker
//! that comes in it: the player has no other tools. Cargo is not used either: there is nothing to resolve.
//!
//! The library exports one symbol. (The compiler would export every function, and a Windows library has room for 65,535:
//! the game has more.) What is compiled stays until the library is made, so a set-up cut short goes on where it was.

use crate::{Result, library};
use sb4_recomp::codegen::LIBRARY;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The library's half of `sb4-runtime`.
const RUNTIME: [(&str, &str); 7] = [
    ("lib.rs", include_str!("../../runtime/src/lib.rs")),
    ("cpu.rs", include_str!("../../runtime/src/cpu.rs")),
    ("mem.rs", include_str!("../../runtime/src/mem.rs")),
    ("module.rs", include_str!("../../runtime/src/module.rs")),
    ("ps.rs", include_str!("../../runtime/src/ps.rs")),
    ("shared.rs", include_str!("../../runtime/src/shared.rs")),
    ("table.rs", include_str!("../../runtime/src/table.rs")),
];
const EXPORT: &str = "lo12_code";

/// A Rust compiler, by the folder it is installed in.
#[derive(Clone)]
pub struct Toolchain {
    pub sysroot: PathBuf,
    /// As it says it: what one version compiled is of no use to another.
    pub version: String,
    /// Run before the compiler with its command line, as cargo's `RUSTC_WRAPPER`: a compile cache.
    pub wrapper: Option<OsString>,
}

/// The system the program is for, as the Rust compiler calls it.
pub const TARGET: &str = if cfg!(windows) {
    "x86_64-pc-windows-gnu"
} else if cfg!(target_arch = "aarch64") {
    "aarch64-unknown-linux-gnu"
} else {
    "x86_64-unknown-linux-gnu"
};
/// As the program's (`game-build/.cargo/config.toml`).
const CPU: &str = if cfg!(target_arch = "x86_64") { "x86-64-v3" } else { "generic" };
const EXE: &str = std::env::consts::EXE_SUFFIX;

/// The oldest version taken from the player's machine: the one the program is tried with.
const OLDEST: (u32, u32) = (1, 100);

impl Toolchain {
    /// The compiler already on this machine, if it has all that is needed: in the path, or where Rust's installer puts
    /// it (which is not in the path of a program opened from the desktop).
    pub fn installed() -> Option<Toolchain> {
        let homes = [std::env::var_os("CARGO_HOME").map(PathBuf::from), std::env::home_dir().map(|home| home.join(".cargo"))];
        let places = homes.into_iter().flatten().map(|home| home.join("bin"));
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .chain(places)
            .map(|folder| folder.join(format!("rustc{EXE}")))
            .filter(|rustc| rustc.is_file())
            .find_map(|rustc| Toolchain::of(&rustc))
    }

    fn of(rustc: &Path) -> Option<Toolchain> {
        let ask = |what: &[&str]| {
            let said = quiet(rustc).args(what).stdin(Stdio::null()).output().ok().filter(|said| said.status.success())?;
            Some(String::from_utf8(said.stdout).ok()?.trim().to_string())
        };
        let version = ask(&["--version"])?;
        if release(&version)? < OLDEST {
            return None;
        }
        let toolchain = Toolchain { sysroot: ask(&["--print", "sysroot"])?.into(), version, wrapper: None };
        toolchain.whole().then_some(toolchain)
    }

    /// Whether it has the standard library for this system and the linker (a distribution's may not).
    fn whole(&self) -> bool {
        let libraries = self.libraries().join("lib");
        let std = std::fs::read_dir(&libraries).is_ok_and(|list| list.flatten().any(|f| f.file_name().to_string_lossy().starts_with("libstd-")));
        let windows = !cfg!(windows) || libraries.join("self-contained/libkernel32.a").exists();
        std && windows && self.linker().exists() && self.sysroot.join("bin").join(format!("rustc{EXE}")).exists()
    }

    fn rustc(&self) -> Command {
        let rustc = self.sysroot.join("bin").join(format!("rustc{EXE}"));
        let mut command = quiet(self.wrapper.as_ref().map_or(rustc.as_path(), Path::new));
        if self.wrapper.is_some() {
            command.arg(rustc);
        }
        // (`--edition=2024` in one: sccache takes the 2024 apart for a second source file, and keeps nothing)
        command.args(["--edition=2024", "--emit", "link", "--cap-lints", "allow", "-C", "opt-level=2", "-C", "strip=none"]);
        command.args(["-C", "codegen-units=1"]); // (11-20 % less CPU time: the pieces are small, and run side by side)
        // A panic in it ends the program (`sb4_runtime::shared`).
        command.args(["-C", &format!("target-cpu={CPU}"), "-C", "panic=abort", "-C", "force-unwind-tables=yes"]);
        command
    }

    fn libraries(&self) -> PathBuf {
        self.sysroot.join("lib/rustlib").join(TARGET)
    }

    fn linker(&self) -> PathBuf {
        self.libraries().join("bin").join(format!("rust-lld{EXE}"))
    }
}

/// How many compilers to run at once.
pub fn jobs() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

/// Makes [`library`] in `folder` from the source in `source`. `progress` is told how much is done, from 0 to 1.
pub fn compile(toolchain: &Toolchain, source: &Path, folder: &Path, jobs: usize, progress: &(dyn Fn(f32) + Sync)) -> Result<PathBuf> {
    let version: String = toolchain.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
    let objects = folder.join(format!("{}-{version}", crate::STAMP));
    std::fs::create_dir_all(objects.join("runtime"))?;
    for (name, text) in RUNTIME {
        std::fs::write(objects.join("runtime").join(name), text)?;
    }
    let mut parts = Vec::new();
    for entry in std::fs::read_dir(source)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(part) = name.strip_suffix(".rs").filter(|_| name != LIBRARY) {
            parts.push(part.to_string());
        }
    }
    parts.sort();

    let build = Build { toolchain, objects: &objects };
    // Without the folder in it, which has the stamp in its name: with it, each stamp's was another, and the compile cache
    // missed every part, which are compiled against it.
    let nowhere = format!("--remap-path-prefix={}=", objects.display());
    build.one("sb4_runtime", &objects.join("runtime/lib.rs"), "rlib", &["--cfg", "game_code", &nowhere])?;
    // The tables and the library's own copies of the runtime and of Rust's: what the parts call besides each other.
    let tables = build.one("lo12_library", &source.join(LIBRARY), "staticlib", &[])?;
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let made = Mutex::new(Vec::new());
    let failed = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                while let Some(part) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match build.one(part, &source.join(part).with_extension("rs"), "rlib", &[]) {
                        Ok(file) => made.lock().unwrap().push(file),
                        Err(e) => {
                            failed.lock().unwrap().get_or_insert(e);
                            next.store(parts.len(), Ordering::Relaxed);
                        }
                    }
                    progress((done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / parts.len() as f32);
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }
    let mut made = made.into_inner().unwrap();
    made.sort();

    let (partial, library) = (objects.join("library"), library(folder));
    link(toolchain, &objects, &tables, &made, &partial)?;
    std::fs::rename(&partial, &library)?;
    std::fs::remove_dir_all(&objects)?;
    Ok(library)
}

struct Build<'a> {
    toolchain: &'a Toolchain,
    objects: &'a Path,
}

impl Build<'_> {
    /// Compiles one crate, unless an earlier run did.
    fn one(&self, name: &str, source: &Path, kind: &str, more: &[&str]) -> Result<PathBuf> {
        let file = |folder: &Path| match kind {
            "staticlib" if cfg!(windows) => folder.join(format!("{name}.lib")),
            "staticlib" => folder.join(format!("lib{name}.a")),
            _ => folder.join(format!("lib{name}.rlib")),
        };
        let done = file(self.objects);
        if done.exists() {
            return Ok(done);
        }
        // Made apart and moved when whole: what a cut leaves half written is not taken for done.
        let partial = self.objects.join(format!("{name}-partial"));
        std::fs::create_dir_all(&partial)?;
        let mut rustc = self.toolchain.rustc();
        rustc.args(["--crate-name", name, "--crate-type", kind, "--target", TARGET]).args(more);
        rustc.arg("--out-dir").arg(&partial).arg("-L").arg(self.objects).arg(source);
        if name != "sb4_runtime" {
            rustc.arg("--extern").arg(joined("sb4_runtime=", &self.objects.join("libsb4_runtime.rlib")));
        }
        run(&mut rustc, name)?;
        let made = [file(&partial), partial.join(format!("lib{name}.a"))].into_iter().find(|f| f.exists());
        std::fs::rename(made.ok_or_else(|| format!("the compiler left no {name}"))?, &done)?;
        std::fs::remove_dir_all(&partial)?;
        Ok(done)
    }
}

fn link(toolchain: &Toolchain, objects: &Path, tables: &Path, parts: &[PathBuf], out: &Path) -> Result<()> {
    // In a file: a Windows command line has no room for them.
    let mut arguments: Vec<OsString> = ["-shared", "--gc-sections", "-u", EXPORT, "-o"].map(Into::into).into();
    arguments.push(out.into());
    if cfg!(windows) {
        let exports = objects.join("exports.def");
        std::fs::write(&exports, format!("EXPORTS\n{EXPORT}\n"))?;
        let own = toolchain.libraries().join("lib/self-contained");
        arguments.extend(["-m", "i386pep", "--dynamicbase", "--high-entropy-va", "--nxcompat", "-e", "DllMainCRTStartup"].map(Into::into));
        arguments.extend([own.join("dllcrt2.o").into(), exports.into(), joined("-L", &own)]);
    } else {
        let exports = objects.join("exports.txt");
        std::fs::write(&exports, format!("{{ global: {EXPORT}; local: *; }};\n"))?;
        arguments.extend(["--eh-frame-hdr", "-z", "relro", "-z", "now"].map(Into::into));
        arguments.push(joined("--version-script=", &exports));
    }
    arguments.push("--start-group".into());
    arguments.push(tables.into());
    arguments.extend(parts.iter().map(Into::into));
    if cfg!(windows) {
        let system = ["mingwex", "mingw32", "msvcrt", "gcc", "gcc_eh", "kernel32", "ntdll", "user32", "userenv", "ws2_32", "dbghelp", "synchronization"];
        arguments.extend(system.map(|name| format!("-l{name}").into()));
    }
    arguments.push("--end-group".into());
    let list = objects.join("link.txt");
    let quoted = |a: &OsString| format!("\"{}\"\n", a.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""));
    std::fs::write(&list, arguments.iter().map(quoted).collect::<String>())?;
    let mut linker = quiet(&toolchain.linker());
    run(linker.args(["-flavor", "gnu"]).arg(joined("@", &list)), "the linker")
}

/// A command that opens no console window on Windows.
fn quiet(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The first two numbers of `rustc 1.100.1 (20ddd0171 2026-11-25)`.
fn release(version: &str) -> Option<(u32, u32)> {
    let mut numbers = version.split(' ').nth(1)?.split('.');
    Some((numbers.next()?.parse().ok()?, numbers.next()?.parse().ok()?))
}

fn joined(option: &str, path: &Path) -> OsString {
    let mut joined = OsString::from(option);
    joined.push(path);
    joined
}

fn run(command: &mut Command, what: &str) -> Result<()> {
    let done = command.stdin(Stdio::null()).output().map_err(|e| format!("{:?}: {e}", command.get_program()))?;
    if !done.status.success() {
        let said = String::from_utf8_lossy(&done.stderr);
        return Err(format!("{what}: {}\n{}", done.status, said.chars().take(4000).collect::<String>()).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_from_what_the_compiler_says() {
        assert_eq!(release("rustc 1.100.1 (20ddd0171 2026-11-25)"), Some((1, 100)));
        assert_eq!(release("rustc 1.102.0-nightly (abc 2026-12-20)"), Some((1, 102)));
        assert_eq!(release("something else"), None);
    }
}
