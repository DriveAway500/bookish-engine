//! End-to-end author journey through the public API (no Tauri needed):
//! create → canvas → edit → flush → commit → export → rename → restore → reopen.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mosaicplus_lib::modules::canvas::{CanvasMeta, Connection, PieceLayout};
use mosaicplus_lib::modules::export::{ExportFormat, ExportOptions, ExportOrdering, ExportSource};
use mosaicplus_lib::modules::git::{Author, Git2Backend, GitBackend};
use mosaicplus_lib::modules::paths::ProjectPath;
use mosaicplus_lib::modules::persist::PersistOptions;
use mosaicplus_lib::modules::project::{App, ProjectConfig, RecentProjects};
use mosaicplus_lib::modules::store::{DomainEvent, ExternalKind};

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn config() -> ProjectConfig {
    ProjectConfig {
        persist: PersistOptions {
            verify_on_write: true,
            max_retries: 1,
            debounce: Duration::from_millis(30),
            max_wait: Duration::from_millis(200),
        },
        reconcile_interval: Duration::from_secs(60),
        resync_interval: Duration::from_millis(100),
        status_debounce: Duration::from_millis(50),
    }
}

fn app(cfg_dir: &Path) -> App {
    App::new(
        Arc::new(|| Arc::new(Git2Backend::new()) as Arc<dyn GitBackend>),
        Arc::new(RecentProjects::new(cfg_dir.join("recent.json"))),
        config(),
    )
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).expect("read file on disk")
}

fn author() -> Author {
    Author {
        name: "Ana".into(),
        email: "ana@example.com".into(),
    }
}

fn export_opts(folder: &str, out: &Path, format: ExportFormat) -> ExportOptions {
    ExportOptions {
        source: ExportSource::Folder(p(folder)),
        format,
        ordering: ExportOrdering::Connections,
        include_toc: true,
        number_chapters: true,
        output: out.to_path_buf(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn author_journey() {
    let sandbox = tempfile::tempdir().expect("sandbox");
    let book = sandbox.path().join("My Book");
    let app = app(&sandbox.path().join("cfg"));

    // 1. create
    let (project, info) = app.create(&book).await.expect("create");
    assert_eq!(info.name, "My Book");
    assert_eq!(info.branch.as_deref(), Some("main"));
    let st = project.state().clone();
    let mut events = project.subscribe();

    // 2. canvas with three chapters whose positions disagree with their arrows
    st.create_canvas(&p("chapters")).expect("canvas");
    for (name, text) in [
        ("one", "# One\nThe beginning."),
        ("two", "# Two\nThe middle."),
        ("three", "# Three\nThe end."),
    ] {
        let path = p(&format!("chapters/{name}.md"));
        st.create_file(&path).expect("create");
        st.write_file(&path, text.into()).expect("write");
    }
    let layout = |x: f64| PieceLayout {
        x,
        y: 0.0,
        w: 320.0,
        h: 240.0,
        collapsed: false,
        ignored: false,
    };
    let mut meta = CanvasMeta::new(p("chapters"));
    meta.pieces.insert(p("chapters/one.md"), layout(900.0));
    meta.pieces.insert(p("chapters/two.md"), layout(450.0));
    meta.pieces.insert(p("chapters/three.md"), layout(0.0));
    meta.connections.push(Connection {
        id: 1,
        from: p("chapters/one.md"),
        to: p("chapters/two.md"),
        label: "then".into(),
    });
    meta.connections.push(Connection {
        id: 2,
        from: p("chapters/two.md"),
        to: p("chapters/three.md"),
        label: String::new(),
    });
    st.save_canvas(&p("chapters"), meta).expect("save canvas");

    // 3. flush: disk now equals memory and nothing is pending
    project.flush().await.expect("flush");
    assert_eq!(read(&book, "chapters/one.md"), "# One\nThe beginning.");
    let json = read(&book, ".mosaicplus/canvases/chapters/.canvas.json");
    assert!(
        json.contains("\"one.md\"") && !json.contains("chapters/one.md"),
        "relative keys on disk"
    );
    assert_eq!(st.dirty_summary().pending_writes, 0);
    assert!(!json.contains('\r') && json.ends_with('\n'));

    // 4. commit, history, clean status
    let c1 = project
        .commit("First draft", &author())
        .await
        .expect("commit");
    assert_eq!(project.log(10, 0).await.expect("log").len(), 1);
    assert_eq!(project.status().await.expect("status").total(), 0);

    // 5. export follows the arrows, not the positions, in both formats
    let md_out = sandbox.path().join("out/book.md");
    let report = project
        .export(
            export_opts("chapters", &md_out, ExportFormat::Markdown),
            ExportFormat::Markdown,
        )
        .await
        .expect("export md");
    assert_eq!((report.documents, report.warnings.len()), (3, 0));
    let md = std::fs::read_to_string(&md_out).expect("md");
    let (a, b, c) = (
        md.find("Chapter 1: One").expect("1"),
        md.find("Chapter 2: Two").expect("2"),
        md.find("Chapter 3: Three").expect("3"),
    );
    assert!(a < b && b < c, "arrow order: {md}");
    let docx_out = sandbox.path().join("out/book.docx");
    project
        .export(
            export_opts("chapters", &docx_out, ExportFormat::Docx),
            ExportFormat::Docx,
        )
        .await
        .expect("export docx");
    assert_eq!(&std::fs::read(&docx_out).expect("docx")[..2], b"PK");

    // 6. an external edit of a clean file is picked up silently
    tokio::time::sleep(Duration::from_millis(400)).await;
    std::fs::write(
        book.join("chapters/two.md"),
        "# Two\nEdited in another editor.",
    )
    .expect("ext");
    let mut seen = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline && !seen {
        if let Ok(Ok(DomainEvent::ExternalChange {
            path,
            kind: ExternalKind::Modified,
        })) = tokio::time::timeout(Duration::from_millis(500), events.recv()).await
        {
            seen = path == p("chapters/two.md");
        }
    }
    assert!(seen, "watcher reported the external edit");
    assert!(st
        .read_file(&p("chapters/two.md"))
        .expect("two")
        .contains("another editor"));
    project
        .commit("Edit two elsewhere", &author())
        .await
        .expect("commit 2");

    // 7. renaming the canvas folder keeps the canvas (its mirror in .mosaicplus follows)
    st.rename(&p("chapters"), &p("story")).expect("rename");
    project.flush().await.expect("flush rename");
    assert!(book
        .join(".mosaicplus/canvases/story/.canvas.json")
        .is_file());
    assert!(!book.join(".mosaicplus/canvases/chapters").exists());
    assert!(
        !book.join("story/story.json").exists(),
        "nothing but the app folder holds canvas files"
    );
    assert!(!book.join("chapters").exists());
    let moved = st.load_canvas(&p("story")).expect("canvas after rename");
    assert!(moved.pieces.contains_key(&p("story/one.md")));
    let report = project
        .export(
            export_opts("story", &md_out, ExportFormat::Markdown),
            ExportFormat::Markdown,
        )
        .await
        .expect("export after rename");
    assert_eq!(report.documents, 3);
    project
        .commit("Rename canvas", &author())
        .await
        .expect("commit 3");

    // 8. restore the first draft: memory and disk both go back, HEAD stays
    let head_before = project.log(1, 0).await.expect("log")[0].id.clone();
    project.restore(&c1.id).await.expect("restore");
    assert_eq!(read(&book, "chapters/two.md"), "# Two\nThe middle.");
    assert_eq!(
        st.read_file(&p("chapters/two.md")).as_deref(),
        Some("# Two\nThe middle.")
    );
    assert!(st.read_file(&p("story/one.md")).is_none());
    assert!(st.load_canvas(&p("chapters")).is_ok());
    assert_eq!(project.log(1, 0).await.expect("log")[0].id, head_before);
    assert_eq!(st.dirty_summary().pending_writes, 0);

    // 9. last unsaved edit survives close, and reopening matches the disk
    st.write_file(
        &p("chapters/one.md"),
        "# One\nRewritten right before closing.".into(),
    )
    .expect("w");
    app.close(false).await.expect("close");
    let (reopened, _) = app.open(&book).await.expect("reopen");
    assert_eq!(
        reopened.state().read_file(&p("chapters/one.md")).as_deref(),
        Some("# One\nRewritten right before closing.")
    );
    assert_eq!(
        read(&book, "chapters/one.md"),
        "# One\nRewritten right before closing."
    );
    assert_eq!(app.recent().list().len(), 1, "same project is listed once");
    app.close(false).await.expect("final close");
}
