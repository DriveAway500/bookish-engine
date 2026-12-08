//! Domain modules of the MosaicPlus backend. Only `ipc` depends on Tauri.

pub mod assets;
pub mod canvas;
pub mod error;
pub mod export;
pub mod fs;
pub mod git;
#[cfg(feature = "tauri-app")]
pub mod ipc;
pub mod paths;
pub mod persist;
pub mod project;
pub mod store;
