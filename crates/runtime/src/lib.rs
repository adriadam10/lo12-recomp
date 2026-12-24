//! Runtime support for recompiled code: guest CPU state, guest memory, and the helpers the
//! generated Rust calls for anything more involved than a register move.
#![deny(unsafe_op_in_unsafe_fn)]

/// `std`'s `eprintln`, but one that loses the line where it cannot be written instead of ending
/// the program: the launcher sends these messages to a file, whose disk may be full.
#[macro_export]
macro_rules! eprintln {
    ($($arg:tt)*) => {{
        let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), ::std::format_args!("{}\n", ::std::format_args!($($arg)*)));
    }};
}

#[cfg(not(game_code))]
pub mod clock;
pub mod cpu;
pub mod mem;
pub mod module;
pub mod ps;
pub mod shared;
pub mod table;

pub use cpu::{Cpu, Registers};
pub use mem::Mem;
#[cfg(not(game_code))]
pub use module::install_modules;
pub use module::{Module, module_loaded, module_unloaded};
pub use ps::Ps;
pub use shared::{Shared, shared};
#[cfg(not(game_code))]
pub use table::install_functions;
pub use table::{Entry, GuestFn, lookup_function};
