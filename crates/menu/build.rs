//! Builds the launcher's C++ part (CMakeLists.txt) and links it, with the system's SDL 3.

fn main() {
    println!("cargo:rerun-if-env-changed=LO12_VERSION");
    let version = std::env::var("LO12_VERSION").unwrap_or_else(|_| "(dev)".into());
    let built = cmake::Config::new(".").profile("Release").define("VERSION", version).build();
    println!("cargo:rustc-link-search=native={}/lib", built.display());
    println!("cargo:rustc-link-lib=static=lo12-menu");
    println!("cargo:rustc-link-lib=static=recomp-menu");
    println!("cargo:rustc-link-lib=dylib=SDL3");
    println!("cargo:rustc-link-lib=dylib=stdc++");
    for path in ["CMakeLists.txt", "cpp", "../../packaging/icon.png", "../../third_party/recomp-menu"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
