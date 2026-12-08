//! Bringing external files into the open project: images and Markdown
//! documents. Everything lands inside the project (never a reference to an
//! outside path) and nothing existing is ever overwritten.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::modules::assets::{
    apply_edits, classify, encode_href, sanitize_stem, scan_image_refs, to_static, ImageKind,
    NameAllocator, RefTarget, MAX_IMAGE_BYTES,
};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs;
use crate::modules::paths::{layout, ProjectPath};
use crate::modules::store::ProjectState;

/// What an imported file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportKind {
    /// An image the author chose: it becomes a canvas item.
    Image,
    /// A Markdown document: it becomes a canvas item.
    Markdown,
    /// An image a Markdown document refers to. It is stored next to the
    /// document so the reference keeps working, but it is not content of its
    /// own (the document already shows it).
    Asset,
}

/// A file that now lives in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportedFile {
    /// Where it came from (absolute path on this machine).
    pub source: String,
    /// Where it is now.
    pub path: ProjectPath,
    /// What it is for.
    pub kind: ImportKind,
}

/// A file that was not imported, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportSkip {
    /// The file (absolute path).
    pub source: String,
    /// Human-readable reason.
    pub reason: String,
}

/// A local image reference that could not be resolved to a usable file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnresolvedReference {
    /// The imported document that holds it.
    pub document: ProjectPath,
    /// The reference as written.
    pub reference: String,
}

/// Outcome of an import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    /// Files now in the project.
    pub imported: Vec<ImportedFile>,
    /// Files that were refused.
    pub skipped: Vec<ImportSkip>,
    /// Image references left as written because the file could not be found
    /// or is not a supported image.
    pub unresolved: Vec<UnresolvedReference>,
    /// Image references whose destination was changed to point at the imported
    /// copy. A document without local images is imported byte for byte.
    pub rewritten_references: usize,
}

/// An image ready to be served to the preview.
#[derive(Debug, Clone)]
pub struct AssetData {
    /// Encoded image (a GIF is its first frame as PNG).
    pub bytes: Vec<u8>,
    /// MIME type of `bytes`.
    pub mime: &'static str,
}

fn target_folder(state: &ProjectState, folder: &ProjectPath) -> MosaicResult<()> {
    if !state.is_dir(folder) {
        return Err(MosaicError::not_found(folder.as_path()));
    }
    let hidden = folder
        .to_string_lossy()
        .split('/')
        .any(|p| p.starts_with('.'));
    if hidden || layout::is_app_path(folder) {
        return Err(MosaicError::InvalidPath {
            reason: "files cannot be imported into a hidden folder".into(),
        });
    }
    Ok(())
}

fn taken_names(state: &ProjectState, folder: &ProjectPath) -> NameAllocator {
    let mut alloc = NameAllocator::new();
    for entry in state.list_dir(folder) {
        alloc.reserve(entry.path.file_name());
    }
    alloc
}

fn place(folder: &ProjectPath, name: &str) -> MosaicResult<ProjectPath> {
    Ok(folder.join(&ProjectPath::new(name)?))
}

fn stem_and_ext(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    (stem, ext)
}

fn skip(source: &Path, reason: impl std::fmt::Display) -> ImportSkip {
    ImportSkip {
        source: source.to_string_lossy().into_owned(),
        reason: reason.to_string(),
    }
}

/// Reads an external image and returns its static form plus the extension the
/// stored copy gets: the original one when it matches the content, otherwise
/// the canonical one (a GIF always becomes `.png`).
fn read_image(source: &Path) -> MosaicResult<(crate::modules::assets::StaticImage, String)> {
    let bytes = fs::read_bytes_limited(source, MAX_IMAGE_BYTES)?;
    let st = to_static(bytes)?;
    let (_, ext) = stem_and_ext(source);
    let ext = if ImageKind::from_extension(&ext) == Some(st.kind) {
        ext
    } else {
        st.kind.extension().to_string()
    };
    Ok((st, ext))
}

/// Imports the chosen images into `folder`.
pub fn import_images(
    state: &ProjectState,
    folder: &ProjectPath,
    sources: &[PathBuf],
) -> MosaicResult<ImportReport> {
    target_folder(state, folder)?;
    let mut alloc = taken_names(state, folder);
    let mut report = ImportReport::default();
    for source in sources {
        if !source.is_absolute() {
            report
                .skipped
                .push(skip(source, "the path is not absolute"));
            continue;
        }
        let (st, ext) = match read_image(source) {
            Ok(v) => v,
            Err(e) => {
                report.skipped.push(skip(source, describe(&e)));
                continue;
            }
        };
        let (stem, _) = stem_and_ext(source);
        let name = alloc.allocate(&sanitize_stem(&stem), &ext);
        let result = place(folder, &name).and_then(|dest| {
            state.add_binary_file(&dest, st.bytes)?;
            Ok(dest)
        });
        match result {
            Ok(path) => report.imported.push(ImportedFile {
                source: source.to_string_lossy().into_owned(),
                path,
                kind: ImportKind::Image,
            }),
            Err(e) => report.skipped.push(skip(source, describe(&e))),
        }
    }
    Ok(report)
}

fn describe(e: &MosaicError) -> String {
    match e {
        MosaicError::Unsupported { reason } => reason.clone(),
        other => other.to_string(),
    }
}

/// Absolute location of a reference found in an external document.
fn external_target(doc_dir: &Path, local: &str) -> PathBuf {
    let normalized = if cfg!(windows) {
        local.to_string()
    } else {
        local.replace('\\', "/")
    };
    let path = Path::new(&normalized);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        doc_dir.join(path)
    }
}

/// Imports external Markdown documents into `folder`. Each document is stored
/// exactly as read, except that the destination of a local image reference is
/// changed to the imported copy of that image (the report counts them).
pub fn import_markdown(
    state: &ProjectState,
    folder: &ProjectPath,
    sources: &[PathBuf],
) -> MosaicResult<ImportReport> {
    target_folder(state, folder)?;
    let mut alloc = taken_names(state, folder);
    let mut report = ImportReport::default();
    for source in sources {
        if !source.is_absolute() {
            report
                .skipped
                .push(skip(source, "the path is not absolute"));
            continue;
        }
        let (stem, ext) = stem_and_ext(source);
        if ext != "md" && ext != "markdown" {
            report
                .skipped
                .push(skip(source, "not a Markdown (.md) file"));
            continue;
        }
        // No size limit on documents.
        let bytes = match fs::read_bytes_limited(source, u64::MAX) {
            Ok(b) => b,
            Err(e) => {
                report.skipped.push(skip(source, describe(&e)));
                continue;
            }
        };
        let Ok(text) = String::from_utf8(bytes) else {
            report.skipped.push(skip(
                source,
                "not valid UTF-8; importing it would alter the text",
            ));
            continue;
        };

        // The document's name: its own when valid, never one that exists.
        let keep = ProjectPath::new(format!("{stem}.md")).is_ok();
        let doc_stem = if keep {
            stem.clone()
        } else {
            sanitize_stem(&stem)
        };
        let doc_name = alloc.allocate(&doc_stem, "md");
        let doc_path = match place(folder, &doc_name) {
            Ok(p) => p,
            Err(e) => {
                report.skipped.push(skip(source, describe(&e)));
                continue;
            }
        };

        // Images first, so the document never points at something missing.
        let doc_dir = source.parent().unwrap_or(Path::new("."));
        let mut copies: HashMap<PathBuf, Option<String>> = HashMap::new();
        let mut edits = Vec::new();
        let mut rewritten = 0;
        let mut unresolved = Vec::new();
        for r in scan_image_refs(&text) {
            let RefTarget::Local(local) = classify(&r.dest) else {
                continue;
            };
            let target = external_target(doc_dir, &local);
            let key = fs::canonicalize(&target).unwrap_or_else(|_| target.clone());
            let name = match copies.get(&key) {
                Some(done) => done.clone(),
                None => {
                    let made = read_image(&target).ok().and_then(|(st, ext)| {
                        let (asset_stem, _) = stem_and_ext(&target);
                        let name = alloc.allocate(&sanitize_stem(&asset_stem), &ext);
                        let dest = place(folder, &name).ok()?;
                        state.add_binary_file(&dest, st.bytes).ok()?;
                        report.imported.push(ImportedFile {
                            source: target.to_string_lossy().into_owned(),
                            path: dest,
                            kind: ImportKind::Asset,
                        });
                        Some(name)
                    });
                    copies.insert(key, made.clone());
                    made
                }
            };
            match (name, r.span) {
                (Some(name), Some(span)) => {
                    let href = encode_href(&name);
                    if text.get(span.clone()) != Some(href.as_str()) {
                        edits.push((span, href));
                        rewritten += 1;
                    }
                }
                _ => unresolved.push(UnresolvedReference {
                    document: doc_path.clone(),
                    reference: r.dest,
                }),
            }
        }

        let content = apply_edits(&text, edits);
        match state.create_file_with_content(&doc_path, content) {
            Ok(()) => {
                report.imported.push(ImportedFile {
                    source: source.to_string_lossy().into_owned(),
                    path: doc_path,
                    kind: ImportKind::Markdown,
                });
                report.rewritten_references += rewritten;
                report.unresolved.extend(unresolved);
            }
            Err(e) => report.skipped.push(skip(source, describe(&e))),
        }
    }
    Ok(report)
}

/// An image of the project, in the form the preview shows it.
pub fn read_asset(state: &ProjectState, path: &ProjectPath) -> MosaicResult<AssetData> {
    if layout::is_app_path(path) || !crate::modules::assets::is_image_path(path) {
        return Err(MosaicError::Unsupported {
            reason: format!("{path} is not a project image"),
        });
    }
    let abs = path.resolve(state.root());
    fs::ensure_within_root(state.root(), &abs)?;
    let st = to_static(fs::read_bytes_limited(&abs, MAX_IMAGE_BYTES)?)?;
    Ok(AssetData {
        mime: st.kind.mime(),
        bytes: st.bytes,
    })
}
