//! Where the app keeps its own files inside a user's project.
//!
//! Everything the app needs to remember lives under one hidden folder at the
//! project root, so the author's own folders contain nothing but their work:
//!
//! ```text
//! <project>/.mosaicplus/book.json                     reading-order settings
//! <project>/.mosaicplus/canvases/.canvas.json         canvas of the project root
//! <project>/.mosaicplus/canvases/<folder>/.canvas.json  canvas of <folder>
//! ```
//!
//! The `canvases` tree mirrors the project's folders, so renaming or deleting
//! a folder is a single rename or delete of its mirror. The canvas file name
//! starts with a dot and hidden folders never have a canvas, so a mirror
//! folder can never collide with the file next to it.

use super::ProjectPath;
use crate::modules::error::{MosaicError, MosaicResult};

/// Name of the hidden folder at the project root.
pub const APP_DIR: &str = ".mosaicplus";
const CANVAS_DIR: &str = "canvases";
const CANVAS_FILE: &str = ".canvas.json";
const BOOK_FILE: &str = "book.json";

fn app_path(rest: &str) -> ProjectPath {
    // The pieces are constants that always form a valid path.
    ProjectPath::new(format!("{APP_DIR}/{rest}")).unwrap_or_else(|_| ProjectPath::root())
}

/// The hidden app folder itself.
pub fn app_dir() -> ProjectPath {
    ProjectPath::new(APP_DIR).unwrap_or_else(|_| ProjectPath::root())
}

/// `.mosaicplus/book.json`.
pub fn book_file() -> ProjectPath {
    app_path(BOOK_FILE)
}

/// Whether `path` is the app folder or lives inside it.
pub fn is_app_path(path: &ProjectPath) -> bool {
    path.to_string_lossy()
        .split('/')
        .next()
        .is_some_and(|first| first == APP_DIR)
}

/// Whether `path` is a file the app reads and writes itself (book settings or
/// a canvas), as opposed to something the author put in the project.
pub fn is_app_data(path: &ProjectPath) -> bool {
    *path == book_file() || canvas_folder(path).is_some()
}

fn hidden_component(folder: &ProjectPath) -> bool {
    folder
        .to_string_lossy()
        .split('/')
        .any(|part| part.starts_with('.'))
}

/// Mirror folder that holds the canvas of `folder` (and of its sub-folders).
/// The root maps to `.mosaicplus/canvases`. Hidden folders have no canvas.
pub fn canvas_dir(folder: &ProjectPath) -> MosaicResult<ProjectPath> {
    if hidden_component(folder) {
        return Err(MosaicError::InvalidPath {
            reason: format!("hidden folder `{folder}` cannot have a canvas"),
        });
    }
    Ok(if folder.is_root() {
        app_path(CANVAS_DIR)
    } else {
        app_path(&format!("{CANVAS_DIR}/{folder}"))
    })
}

/// File that stores the canvas of `folder` (the root is a valid folder).
pub fn canvas_file(folder: &ProjectPath) -> MosaicResult<ProjectPath> {
    let dir = canvas_dir(folder)?;
    ProjectPath::new(format!("{dir}/{CANVAS_FILE}"))
}

/// The folder a canvas file belongs to; `None` when `path` is not a canvas file.
pub fn canvas_folder(path: &ProjectPath) -> Option<ProjectPath> {
    let text = path.to_string_lossy();
    let rest = text.strip_prefix(APP_DIR)?.strip_prefix('/')?;
    let rest = rest.strip_prefix(CANVAS_DIR)?.strip_prefix('/')?;
    if rest == CANVAS_FILE {
        return Some(ProjectPath::root());
    }
    let folder = rest.strip_suffix(CANVAS_FILE)?.strip_suffix('/')?;
    let folder = ProjectPath::new(folder).ok()?;
    (!hidden_component(&folder)).then_some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("valid path")
    }

    #[test]
    fn book_and_app_dir_live_under_the_app_folder() {
        assert_eq!(book_file(), p(".mosaicplus/book.json"));
        assert_eq!(app_dir(), p(".mosaicplus"));
        assert!(is_app_path(&app_dir()));
        assert!(is_app_path(&book_file()));
        assert!(!is_app_path(&p("book.json")));
        assert!(!is_app_path(&p("notes/.mosaicplus/x")));
        assert!(!is_app_path(&p(".mosaicplus-other/x")));
    }

    #[test]
    fn canvas_files_mirror_the_folder_tree() {
        assert_eq!(
            canvas_file(&ProjectPath::root()).expect("root"),
            p(".mosaicplus/canvases/.canvas.json")
        );
        assert_eq!(
            canvas_file(&p("novel")).expect("novel"),
            p(".mosaicplus/canvases/novel/.canvas.json")
        );
        assert_eq!(
            canvas_file(&p("novel/part 1")).expect("nested"),
            p(".mosaicplus/canvases/novel/part 1/.canvas.json")
        );
        assert_eq!(
            canvas_dir(&p("a")).expect("dir"),
            p(".mosaicplus/canvases/a")
        );
        assert_eq!(
            canvas_dir(&ProjectPath::root()).expect("root dir"),
            p(".mosaicplus/canvases")
        );
    }

    #[test]
    fn canvas_folder_is_the_inverse_of_canvas_file() {
        for folder in ["", "a", "a/b", "a/b c/d"] {
            let folder = if folder.is_empty() {
                ProjectPath::root()
            } else {
                p(folder)
            };
            let file = canvas_file(&folder).expect("file");
            assert_eq!(canvas_folder(&file), Some(folder.clone()), "{file}");
            assert!(is_app_data(&file));
        }
    }

    #[test]
    fn non_canvas_paths_are_not_canvas_files() {
        for other in [
            "a/a.json",
            "a/.canvas.json",
            ".mosaicplus/canvases/a/other.json",
            ".mosaicplus/canvases/a/.canvas.json.bak",
            ".mosaicplus/other/.canvas.json",
            ".mosaicplus/canvases",
            ".mosaicplus/canvases/a",
        ] {
            assert_eq!(canvas_folder(&p(other)), None, "{other}");
            assert!(!is_app_data(&p(other)), "{other}");
        }
    }

    #[test]
    fn hidden_folders_have_no_canvas() {
        assert!(canvas_file(&p(".hidden")).is_err());
        assert!(canvas_file(&p("a/.hidden/b")).is_err());
        assert_eq!(
            canvas_folder(&p(".mosaicplus/canvases/.x/.canvas.json")),
            None
        );
    }
}
