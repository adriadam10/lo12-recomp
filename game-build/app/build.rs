//! Puts the icon and the manifest into the Windows program, and tells the Linux one to find SDL beside it.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows.manifest");
    println!("cargo:rerun-if-changed=../../packaging/icon.ico");
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if system == "linux" {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
    if system == "windows" {
        let out = format!("{}/windows.o", std::env::var("OUT_DIR").unwrap());
        // MSYS2 calls it by its plain name; a cross toolchain, by its long one.
        let made = ["x86_64-w64-mingw32-windres", "windres"].iter().any(|windres| {
            Command::new(windres).current_dir("../../packaging").args(["windows.rc", "-O", "coff", "-o", &out]).status().is_ok_and(|s| s.success())
        });
        assert!(made, "windres is needed for the program's icon and manifest");
        println!("cargo:rustc-link-arg-bins={out}");
    }
}
