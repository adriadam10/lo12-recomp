//! From an executable to its code running, as the player's machine does it, with a program of two functions made here.
//! With the compiler installed, or, with `LO12_FETCH=1`, with the one the program downloads.

use lo12_code::compile::{Toolchain, compile};
use lo12_code::toolchain;
use sb4_recomp::{Analysis, Config, Options, RegionMap, generate};
use sb4_runtime::shared::{Open, shared};
use sb4_runtime::{Cpu, Entry, GuestFn, Mem, install_functions, lookup_function};
use std::sync::OnceLock;

const BASE: u32 = 0x8000_4000;
const CODE: [u32; 7] = [
    0x7FE8_02A6, // mflr r31
    0x4800_0011, // bl hooked
    0x7FE8_03A6, // mtlr r31
    0x1C63_000A, // mulli r3, r3, 10
    0x4E80_0020, // blr
    0x3863_0001, // hooked: addi r3, r3, 1
    0x4E80_0020, // blr
];
const HOOKED: u32 = BASE + 5 * 4;

static ORIGINAL: OnceLock<GuestFn> = OnceLock::new();

/// Twice what the translated original gives.
extern "C" fn hook(c: &mut Cpu) {
    ORIGINAL.get().unwrap()(c);
    c.r[3] *= 2;
}

fn executable() -> Vec<u8> {
    let mut dol = vec![0u8; 0x100];
    let mut put = |at: usize, value: u32| dol[at..at + 4].copy_from_slice(&value.to_be_bytes());
    put(0x00, 0x100);
    put(0x48, BASE);
    put(0x90, 4 * CODE.len() as u32);
    put(0xE0, BASE);
    dol.extend(CODE.iter().flat_map(|word| word.to_be_bytes()));
    dol
}

#[test]
fn the_library_runs_and_calls_the_program_back() {
    let folder = std::env::temp_dir().join(format!("lo12-library-{}", std::process::id()));
    let source = folder.join("source");
    std::fs::create_dir_all(&source).unwrap();
    let analysis = Analysis::run_with(&sb4_dol::Dol::parse(executable()).unwrap(), &[HOOKED]);
    let config = Config::parse(&format!("hook {HOOKED:08x} test")).unwrap();
    let region = RegionMap::parse("game TEST01\nrange 80000000 81800000 0").unwrap();
    generate(&analysis, &source, &Options { parts: 2, config, region, modules: Vec::new() }).unwrap();

    let toolchain = if std::env::var_os("LO12_FETCH").is_some() {
        toolchain::get(&folder, &|_| ()).unwrap()
    } else {
        Toolchain::installed().expect("a Rust compiler with its linker; or LO12_FETCH=1")
    };
    let library = compile(&toolchain, &source, &folder, 2, &|_| ()).unwrap();

    // SAFETY: the library was made just now by this same crate, and is never unloaded.
    let code = unsafe {
        let library = libloading::Library::new(&library).unwrap();
        let open: Open = *library.get(b"lo12_code\0").unwrap();
        std::mem::forget(library);
        open(shared())
    };
    // SAFETY: the tables are the library's own statics, as long as it says.
    let (functions, originals, hooks) = unsafe {
        (
            std::slice::from_raw_parts(code.functions, code.functions_len),
            std::slice::from_raw_parts(code.originals, code.originals_len),
            std::slice::from_raw_parts(code.hooks, code.hooks_len),
        )
    };
    let addresses = |entries: &[Entry]| entries.iter().map(|e| e.address).collect::<Vec<_>>();
    assert_eq!((addresses(functions), addresses(originals)), (vec![BASE, HOOKED], vec![HOOKED]));
    assert_eq!(hooks.iter().map(|h| h.name()).collect::<Vec<_>>(), ["test"]);
    let _ = ORIGINAL.set(originals[0].run);
    hooks[0].set(hook);
    install_functions(functions);

    let mut cpu = Cpu::new(Mem::new());
    cpu.r[3] = 4;
    lookup_function(BASE).unwrap()(&mut cpu);
    assert_eq!(cpu.r[3], (4 + 1) * 2 * 10);
    let _ = std::fs::remove_dir_all(folder);
}
