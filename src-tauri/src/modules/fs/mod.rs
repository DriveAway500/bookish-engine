//! The only module that touches the disk (plus `project/recent.rs` through
//! [`write_atomic`]). Blocking API: async callers use `spawn_blocking`.

mod atomic;
mod read;
mod tree;
mod watch;

pub use atomic::{
    canonicalize, create_dir, dir_is_empty, ensure_within_root, file_meta, hash_bytes, hash_file,
    probe, remove_path, rename_path, write_atomic, Blake3Hash, Probe, TEMP_PREFIX,
};
pub use read::{read_bytes_limited, read_with_limit, Encoding, ReadResult};
pub use tree::{scan_tree, ScanOptions};
pub use watch::{FsEvent, WatcherHandle};
