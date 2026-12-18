//! Enforces the module dependency graph and the "no surprises" rules by
//! scanning the sources.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Production code only: drops `tests.rs` files and inline `mod tests { .. }`.
fn production_source(path: &Path) -> Option<String> {
    if path.file_name().is_some_and(|n| n == "tests.rs") {
        return None;
    }
    let text = fs::read_to_string(path).expect("read");
    let cut = text.find("#[cfg(test)]\nmod tests {").unwrap_or(text.len());
    Some(text[..cut].to_string())
}

fn code_lines(src: &str) -> impl Iterator<Item = &str> {
    src.lines().filter(|l| {
        let t = l.trim_start();
        !(t.starts_with("//") || t.starts_with("///") || t.starts_with("//!"))
    })
}

fn modules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modules")
}

fn allowed() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let m: [(&str, &[&str]); 11] = [
        ("error", &[]),
        ("assets", &["error", "paths"]),
        ("paths", &["error"]),
        ("fs", &["error", "paths"]),
        ("canvas", &["error", "paths"]),
        ("persist", &["error", "fs", "paths"]),
        ("store", &["error", "paths", "fs", "canvas", "persist"]),
        ("git", &["error", "paths", "canvas"]),
        (
            "export",
            &["error", "paths", "fs", "canvas", "store", "assets"],
        ),
        (
            "project",
            &[
                "error", "paths", "fs", "canvas", "persist", "store", "git", "export", "assets",
            ],
        ),
        (
            "ipc",
            &[
                "error", "paths", "fs", "canvas", "persist", "store", "git", "export", "project",
                "assets",
            ],
        ),
    ];
    m.into_iter()
        .map(|(k, v)| (k, v.iter().copied().collect()))
        .collect()
}

#[test]
fn module_dependency_graph_is_respected() {
    let allowed = allowed();
    let mut files = Vec::new();
    rust_files(&modules_dir(), &mut files);
    let mut violations = Vec::new();
    for file in files {
        let rel = file.strip_prefix(modules_dir()).expect("rel");
        let module = match rel.components().next() {
            Some(c) => c.as_os_str().to_string_lossy().into_owned(),
            None => continue,
        };
        let module = module.trim_end_matches(".rs").to_string();
        let Some(rules) = allowed.get(module.as_str()) else {
            continue;
        };
        let Some(src) = production_source(&file) else {
            continue;
        };
        for line in code_lines(&src) {
            let mut rest = line;
            while let Some(i) = rest.find("crate::modules::") {
                let after = &rest[i + "crate::modules::".len()..];
                let dep: String = after
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if dep != module && !rules.contains(dep.as_str()) && !dep.is_empty() {
                    violations.push(format!("{} -> {dep} ({})", module, rel.display()));
                }
                rest = after;
            }
        }
    }
    assert!(
        violations.is_empty(),
        "forbidden dependencies:\n{}",
        violations.join("\n")
    );
}

#[test]
fn tauri_is_only_used_by_ipc() {
    let mut files = Vec::new();
    rust_files(&modules_dir(), &mut files);
    let mut hits = Vec::new();
    for file in files {
        let rel = file.strip_prefix(modules_dir()).expect("rel").to_path_buf();
        if rel.starts_with("ipc") {
            continue;
        }
        let Some(src) = production_source(&file) else {
            continue;
        };
        for line in code_lines(&src) {
            if (line.contains("tauri::") || line.contains("use tauri")) && !line.contains("feature")
            {
                hits.push(format!("{}: {line}", rel.display()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "tauri leaked outside ipc:\n{}",
        hits.join("\n")
    );
}

#[test]
fn only_fs_touches_std_fs_with_documented_exceptions() {
    // The Git layer works on the working tree itself: `compare.rs` reads link targets and hashes
    // files that have no object yet, exactly like `git2_impl.rs` does for `.git/info/exclude`.
    let exceptions = ["git/git2_impl.rs", "git/compare.rs", "project/recent.rs"];
    let mut files = Vec::new();
    rust_files(&modules_dir(), &mut files);
    let mut hits = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(modules_dir())
            .expect("rel")
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("fs/") || exceptions.contains(&rel.as_str()) {
            continue;
        }
        let Some(src) = production_source(&file) else {
            continue;
        };
        for line in code_lines(&src) {
            if line.contains("std::fs") || line.contains("use std::fs") {
                hits.push(format!("{rel}: {line}"));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "disk access outside fs:\n{}",
        hits.join("\n")
    );
}

#[test]
fn production_code_has_no_panicking_shortcuts_or_unsafe() {
    let mut files = Vec::new();
    rust_files(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src").as_path(),
        &mut files,
    );
    let mut hits = Vec::new();
    for file in files {
        let rel = file.display().to_string();
        let Some(src) = production_source(&file) else {
            continue;
        };
        for line in code_lines(&src) {
            for bad in [
                ".unwrap()",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
                "unsafe ",
            ] {
                if line.contains(bad) {
                    hits.push(format!("{rel}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "forbidden constructs:\n{}",
        hits.join("\n")
    );
    let lib =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).expect("lib");
    assert!(lib.contains("#![forbid(unsafe_code)]"));
}
