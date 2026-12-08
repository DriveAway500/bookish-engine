//! Image assets: which files are images, validation, the static form used
//! everywhere (a GIF is always its first frame), deterministic names for
//! exported copies and the Markdown image references found in documents.
//!
//! Pure module: it never touches the disk. Callers (`project`, `export`) read
//! and write the bytes through `fs`.

mod kind;
mod naming;
mod refs;
#[cfg(test)]
mod tests;

pub use kind::{is_image_path, to_static, ImageKind, StaticImage, MAX_IMAGE_BYTES};
pub use naming::{alt_text, encode_href, escape_alt, sanitize_stem, NameAllocator};
pub use refs::{
    apply_edits, classify, resolve_in_project, scan_image_refs, split_suffix, ImageRef, RefTarget,
};
