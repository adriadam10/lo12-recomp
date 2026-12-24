//! Static recompiler: function discovery and Rust code generation.
#![forbid(unsafe_code)]

pub mod analysis;
pub mod codegen;
pub mod config;
pub mod module;
pub mod region;

pub use analysis::{Analysis, Block, Code, EntryKind, Function, JumpTable};
pub use codegen::{GenStats, Options, generate};
pub use config::Config;
pub use module::Linked;
pub use region::RegionMap;
