use std::io::Cursor;

use image::{ImageFormat, ImageReader, Limits};

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

/// Largest image file the app will read into memory (128 MiB).
pub const MAX_IMAGE_BYTES: u64 = 128 * 1024 * 1024;
/// Allocation ceiling for decoding a GIF frame (256 MiB).
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;

/// Image formats the canvas supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    /// PNG.
    Png,
    /// JPEG (`.jpg` / `.jpeg`).
    Jpeg,
    /// WebP.
    Webp,
    /// GIF. Always handled as a static image (see [`to_static`]).
    Gif,
}

impl ImageKind {
    /// Kind for a file extension (case-insensitive, without the dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "gif" => Some(Self::Gif),
            _ => None,
        }
    }

    /// Kind for a project path, judged by its extension.
    pub fn from_path(path: &ProjectPath) -> Option<Self> {
        path.extension().and_then(Self::from_extension)
    }

    /// Kind of `bytes`, judged by the file signature.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
            Some(Self::Webp)
        } else {
            None
        }
    }

    /// Canonical lower-case extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
        }
    }

    /// MIME type of the bytes as stored.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
        }
    }
}

/// Whether `path` names a supported image (by extension).
pub fn is_image_path(path: &ProjectPath) -> bool {
    ImageKind::from_path(path).is_some()
}

/// Image bytes in the form the rest of the app uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticImage {
    /// Format of `bytes`. Never [`ImageKind::Gif`].
    pub kind: ImageKind,
    /// The encoded image.
    pub bytes: Vec<u8>,
}

/// Validates `bytes` by signature and returns their static form: PNG, JPEG and
/// WebP are returned untouched; a GIF becomes a PNG of its first frame, so no
/// animation survives import, preview or export.
pub fn to_static(bytes: Vec<u8>) -> MosaicResult<StaticImage> {
    match ImageKind::sniff(&bytes) {
        None => Err(MosaicError::Unsupported {
            reason: "not a PNG, JPEG, WebP or GIF image".into(),
        }),
        Some(ImageKind::Gif) => Ok(StaticImage {
            kind: ImageKind::Png,
            bytes: gif_first_frame_png(&bytes)?,
        }),
        Some(kind) => Ok(StaticImage { kind, bytes }),
    }
}

fn gif_first_frame_png(bytes: &[u8]) -> MosaicResult<Vec<u8>> {
    let invalid = |e: image::ImageError| MosaicError::Unsupported {
        reason: format!("invalid GIF: {e}"),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Gif);
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    // The GIF decoder yields the first frame, composited on the logical screen.
    let frame = reader.decode().map_err(invalid)?;
    let mut out = Cursor::new(Vec::new());
    frame
        .write_to(&mut out, ImageFormat::Png)
        .map_err(invalid)?;
    Ok(out.into_inner())
}
