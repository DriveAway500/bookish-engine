//! The images a generated document needs: which ones, under which file names,
//! and how they are written next to the exported Markdown file.

use std::collections::HashMap;
use std::path::Path;

use super::ExportWarning;
use crate::modules::assets::{
    alt_text, apply_edits, classify, encode_href, escape_alt, resolve_in_project, sanitize_stem,
    scan_image_refs, to_static, ImageKind, NameAllocator, RefTarget, StaticImage, MAX_IMAGE_BYTES,
};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{self, Probe};
use crate::modules::paths::ProjectPath;
use crate::modules::store::ProjectState;

/// Collects the image assets of one export, giving each distinct project file
/// one deterministic, collision-free name in the output folder.
pub(super) struct AssetPlan<'a> {
    state: &'a ProjectState,
    alloc: NameAllocator,
    files: Vec<(ProjectPath, String)>,
    index: HashMap<ProjectPath, usize>,
}

impl<'a> AssetPlan<'a> {
    pub(super) fn new(state: &'a ProjectState) -> Self {
        Self {
            state,
            alloc: NameAllocator::new(),
            files: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Output file name for `path`, allocating it on first use. `None` when the
    /// file is not a supported image or is not on disk.
    pub(super) fn register(&mut self, path: &ProjectPath) -> Option<String> {
        if let Some(i) = self.index.get(path) {
            return self.files.get(*i).map(|(_, name)| name.clone());
        }
        let kind = ImageKind::from_path(path)?;
        let abs = path.resolve(self.state.root());
        if !matches!(fs::probe(&abs), Ok(Probe::File { .. })) {
            return None;
        }
        let file = path.file_name();
        let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
        // A GIF is exported as the PNG of its first frame.
        let ext = if kind == ImageKind::Gif {
            "png"
        } else {
            kind.extension()
        };
        let name = self.alloc.allocate(&sanitize_stem(stem), ext);
        self.index.insert(path.clone(), self.files.len());
        self.files.push((path.clone(), name.clone()));
        Some(name)
    }

    /// The Markdown for an image that is a canvas item, e.g.
    /// `![Example image](example-image.png)`.
    pub(super) fn image_markdown(&mut self, path: &ProjectPath) -> Option<String> {
        let name = self.register(path)?;
        let file = path.file_name();
        let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
        Some(format!(
            "![{}]({})",
            escape_alt(&alt_text(stem)),
            encode_href(&name)
        ))
    }

    /// Rewrites the local image references of a document so they point at the
    /// exported copies. External URLs and everything else stay byte-identical.
    pub(super) fn rewrite_doc(
        &mut self,
        doc: &ProjectPath,
        content: &str,
        warnings: &mut Vec<ExportWarning>,
    ) -> String {
        let dir = doc.parent_folder().unwrap_or_else(ProjectPath::root);
        let mut edits = Vec::new();
        for r in scan_image_refs(content) {
            let RefTarget::Local(local) = classify(&r.dest) else {
                continue;
            };
            let name = resolve_in_project(&dir, &local).and_then(|p| self.register(&p));
            match (name, r.span) {
                (Some(name), Some(span)) => edits.push((span, encode_href(&name))),
                _ => warnings.push(ExportWarning::UnresolvedImage {
                    path: doc.clone(),
                    reference: r.dest,
                }),
            }
        }
        apply_edits(content, edits)
    }

    /// Number of distinct images collected so far.
    pub(super) fn len(&self) -> usize {
        self.files.len()
    }

    /// The image in its static form (what is exported and embedded).
    pub(super) fn static_bytes(&self, path: &ProjectPath) -> MosaicResult<StaticImage> {
        let bytes = fs::read_bytes_limited(&path.resolve(self.state.root()), MAX_IMAGE_BYTES)?;
        to_static(bytes)
    }

    /// Writes every collected image into `dir`. An identical file already there
    /// is left alone; a different one is replaced and reported. Returns how many
    /// images are in place.
    pub(super) fn write_to(
        &self,
        dir: &Path,
        warnings: &mut Vec<ExportWarning>,
    ) -> MosaicResult<usize> {
        let mut written = 0;
        for (path, name) in &self.files {
            let st = match self.static_bytes(path) {
                Ok(st) => st,
                Err(MosaicError::Unsupported { .. }) => {
                    warnings.push(ExportWarning::MissingImage { path: path.clone() });
                    continue;
                }
                Err(e) => return Err(e),
            };
            let dest = dir.join(name);
            match fs::probe(&dest)? {
                Probe::Missing => {}
                Probe::File { .. } => {
                    if fs::hash_file(&dest)? == fs::hash_bytes(&st.bytes) {
                        written += 1;
                        continue;
                    }
                    warnings.push(ExportWarning::AssetOverwritten {
                        file_name: name.clone(),
                    });
                }
                Probe::Dir | Probe::Other => {
                    return Err(MosaicError::Export {
                        reason: format!("{name} exists in the output folder and is not a file"),
                    });
                }
            }
            fs::write_atomic(&dest, &st.bytes)?;
            written += 1;
        }
        Ok(written)
    }
}
