from __future__ import annotations

import tempfile
import unittest
import zipfile
from pathlib import Path, PurePosixPath

from archiver.archive import archive_directories, build_archive_plan
from archiver.exclusions import ExclusionMatcher
from archiver.gitignore import is_ignored, parse_gitignore
from archiver.scanner import scan_directories
from archiver.tree_index import DirectoryIndex


class DirectoryIndexTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name) / "Project"
        (self.root / "src" / "components").mkdir(parents=True)
        (self.root / "src" / "hooks").mkdir(parents=True)
        (self.root / "docs").mkdir()
        (self.root / ".hidden").mkdir()
        (self.root / "target").mkdir()
        (self.root / "src-tauri" / "modules").mkdir(parents=True)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def test_directory_ids_are_unique_and_root_is_zero(self) -> None:
        index, warnings = scan_directories(
            self.root,
            ExclusionMatcher({"target"}),
            respect_gitignore=False,
        )
        self.assertFalse(warnings)
        self.assertEqual(index.root_node.identifier, 0)
        identifiers = [node.identifier for node in index._by_id.values()]
        self.assertEqual(len(identifiers), len(set(identifiers)))
        self.assertNotIn("target", [node.name for node in index._by_id.values()])

    def test_hidden_directories_are_indexed_by_default_and_filtered_on_request(self) -> None:
        default_index, _ = scan_directories(
            self.root,
            ExclusionMatcher(),
            respect_gitignore=False,
        )
        hidden_index, _ = scan_directories(
            self.root,
            ExclusionMatcher(ignore_hidden=True),
            respect_gitignore=False,
        )
        default_names = {node.name for node in default_index._by_id.values()}
        hidden_names = {node.name for node in hidden_index._by_id.values()}
        self.assertIn(".hidden", default_names)
        self.assertNotIn(".hidden", hidden_names)

    def test_multi_selection_and_overlapping_selection(self) -> None:
        index = DirectoryIndex(self.root)
        src = index.add_directory(index.root_node, self.root / "src")
        components = index.add_directory(src, self.root / "src" / "components")
        docs = index.add_directory(index.root_node, self.root / "docs")

        selected = index.parse_selection(
            f"{components.identifier}, {src.identifier}, {docs.identifier}"
        )
        self.assertEqual(
            [node.relative_path.as_posix() for node in selected],
            ["src", "docs"],
        )

    def test_root_selection_collapses_other_ids_and_duplicates(self) -> None:
        index = DirectoryIndex(self.root)
        child = index.add_directory(index.root_node, self.root / "docs")
        selected = index.parse_selection(f"{child.identifier},0,{child.identifier}")
        self.assertEqual(len(selected), 1)
        self.assertEqual(selected[0].identifier, 0)

    def test_invalid_and_empty_selections_are_rejected(self) -> None:
        index = DirectoryIndex(self.root)
        with self.assertRaises(ValueError):
            index.parse_selection("")
        with self.assertRaises(ValueError):
            index.parse_selection("999")
        with self.assertRaises(ValueError):
            index.parse_selection("abc")


class ExclusionTests(unittest.TestCase):
    def test_name_path_glob_and_hidden_exclusions(self) -> None:
        matcher = ExclusionMatcher(
            {"node_modules", "src/generated/**", "*.cache"},
            ignore_hidden=True,
        )
        self.assertTrue(matcher.is_excluded(PurePosixPath("node_modules/pkg/a.js"), is_dir=False))
        self.assertTrue(matcher.is_excluded(PurePosixPath("src/generated/out.ts"), is_dir=False))
        self.assertTrue(matcher.is_excluded(PurePosixPath("tmp/session.cache"), is_dir=False))
        self.assertTrue(matcher.is_excluded(PurePosixPath(".config/settings.json"), is_dir=False))
        self.assertFalse(matcher.is_excluded(PurePosixPath("src/main.ts"), is_dir=False))

    def test_hidden_paths_are_included_by_default(self) -> None:
        matcher = ExclusionMatcher({".git"})
        self.assertFalse(matcher.is_excluded(PurePosixPath(".vscode/settings.json"), is_dir=False))


class GitIgnoreTests(unittest.TestCase):
    def test_patterns_wildcards_anchoring_directory_and_negation(self) -> None:
        rules = parse_gitignore(
            """# comment
*.log
!important.log
/build/
/root-only.txt
cache/**/temp?.dat
*.data
!keep.data
"""
        )
        cases = {
            "app.log": (False, True),
            "important.log": (False, False),
            "nested/app.log": (False, True),
            "build": (True, True),
            "build/output.bin": (False, True),
            "root-only.txt": (False, True),
            "nested/root-only.txt": (False, False),
            "cache/a/b/temp1.dat": (False, True),
            "remove.data": (False, True),
            "keep.data": (False, False),
        }
        for name, (is_dir, expected) in cases.items():
            with self.subTest(name=name):
                self.assertEqual(
                    is_ignored(PurePosixPath(name), is_dir=is_dir, rules=rules),
                    expected,
                )

    def test_escaped_wildcards_and_spaces_are_literal(self) -> None:
        rules = parse_gitignore("literal\\*.txt\nescaped\\ space.txt\n")
        self.assertTrue(
            is_ignored(PurePosixPath("literal*.txt"), is_dir=False, rules=rules)
        )
        self.assertFalse(
            is_ignored(PurePosixPath("literal-name.txt"), is_dir=False, rules=rules)
        )
        self.assertTrue(
            is_ignored(PurePosixPath("escaped space.txt"), is_dir=False, rules=rules)
        )

    def test_invalid_pattern_is_reported_and_does_not_abort_parsing(self) -> None:
        warnings: list[str] = []
        rules = parse_gitignore("[z-a]\n*.tmp\n", warnings=warnings)
        self.assertEqual(len(rules), 1)
        self.assertEqual(rules[0].pattern, "*.tmp")
        self.assertEqual(len(warnings), 1)
        self.assertIn("Invalid .gitignore pattern", warnings[0])

    def test_nested_gitignore_is_relative_to_its_directory(self) -> None:
        root_rules = parse_gitignore("*.log\n")
        nested_rules = parse_gitignore("*.tmp\n!important.tmp\n", PurePosixPath("nested"))
        rules = root_rules + nested_rules
        self.assertTrue(is_ignored(PurePosixPath("nested/file.log"), is_dir=False, rules=rules))
        self.assertTrue(is_ignored(PurePosixPath("nested/file.tmp"), is_dir=False, rules=rules))
        self.assertFalse(
            is_ignored(PurePosixPath("nested/important.tmp"), is_dir=False, rules=rules)
        )


class ArchiveTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name) / "Project"
        (self.root / "src" / "components").mkdir(parents=True)
        (self.root / "src" / "empty").mkdir()
        (self.root / "docs").mkdir()
        (self.root / ".hidden_dir").mkdir()
        (self.root / "src" / "main.py").write_text("print('hello')\n", encoding="utf-8")
        (self.root / "src" / "components" / "button.tsx").write_text(
            "export {};\n", encoding="utf-8"
        )
        (self.root / "docs" / "guide.md").write_text("# Guide\n", encoding="utf-8")
        (self.root / ".hidden_dir" / "secret.txt").write_text("hidden\n", encoding="utf-8")
        (self.root / ".hidden_file").write_text("hidden file\n", encoding="utf-8")

    def tearDown(self) -> None:
        self.temp.cleanup()

    def test_archive_multiple_directories_and_preserve_paths(self) -> None:
        destination = Path(self.temp.name) / "selected.zip"
        result = archive_directories(
            root=self.root,
            directories=[self.root / "src", self.root / "src" / "components", self.root / "docs"],
            destination=destination,
            exclusions=(),
            respect_gitignore=False,
        )
        self.assertEqual(result.files_archived, 3)
        with zipfile.ZipFile(destination) as archive:
            names = archive.namelist()
        self.assertEqual(len(names), len(set(names)))
        self.assertIn("src/main.py", names)
        self.assertIn("src/components/button.tsx", names)
        self.assertIn("docs/guide.md", names)
        self.assertIn("src/empty/", names)
        self.assertNotIn("Project/src/main.py", names)

    def test_root_selection_has_no_extra_wrapper_and_skips_archive_itself(self) -> None:
        destination = self.root / "mosaicplus_full_project.zip"
        result = archive_directories(
            root=self.root,
            directories=[self.root],
            destination=destination,
            exclusions=(),
            respect_gitignore=False,
        )
        self.assertEqual(result.files_archived, 5)
        with zipfile.ZipFile(destination) as archive:
            names = archive.namelist()
        self.assertIn("src/main.py", names)
        self.assertIn("docs/guide.md", names)
        self.assertIn(".hidden_dir/secret.txt", names)
        self.assertIn(".hidden_file", names)
        self.assertNotIn(destination.name, names)
        self.assertFalse(any(name.startswith("Project/") for name in names))

    def test_hidden_files_and_directories_can_be_ignored(self) -> None:
        destination = Path(self.temp.name) / "no_hidden.zip"
        archive_directories(
            root=self.root,
            directories=[self.root],
            destination=destination,
            exclusions=(),
            ignore_hidden=True,
            respect_gitignore=False,
        )
        with zipfile.ZipFile(destination) as archive:
            names = archive.namelist()
        self.assertFalse(any(name.startswith(".hidden_dir/") for name in names))
        self.assertNotIn(".hidden_file", names)

    def test_gitignore_and_explicit_exclusions_apply_to_archive(self) -> None:
        (self.root / ".gitignore").write_text("*.md\n!keep.md\n", encoding="utf-8")
        (self.root / "keep.md").write_text("kept\n", encoding="utf-8")
        (self.root / "drop.md").write_text("ignored\n", encoding="utf-8")
        (self.root / "src" / "generated").mkdir()
        (self.root / "src" / "generated" / "auto.py").write_text("generated\n", encoding="utf-8")
        (self.root / "docs" / ".gitignore").write_text("*.guide\n!keep.guide\n", encoding="utf-8")
        (self.root / "docs" / "drop.guide").write_text(
            "ignored by nested rules\n", encoding="utf-8"
        )
        (self.root / "docs" / "keep.guide").write_text("included by negation\n", encoding="utf-8")
        destination = Path(self.temp.name) / "filtered.zip"
        archive_directories(
            root=self.root,
            directories=[self.root],
            destination=destination,
            exclusions={"src/generated"},
            respect_gitignore=True,
        )
        with zipfile.ZipFile(destination) as archive:
            names = archive.namelist()
        self.assertIn("keep.md", names)
        self.assertNotIn("drop.md", names)
        self.assertNotIn("src/generated/auto.py", names)
        self.assertNotIn("docs/drop.guide", names)
        self.assertIn("docs/keep.guide", names)

    def test_plan_reports_unreadable_or_excluded_files_as_skipped(self) -> None:
        (self.root / "skip.tmp").write_text("skip\n", encoding="utf-8")
        plan = build_archive_plan(
            root=self.root,
            directories=[self.root],
            exclusions={"*.tmp"},
            respect_gitignore=False,
        )
        self.assertGreaterEqual(plan.skipped_files, 1)
        self.assertNotIn("skip.tmp", [item.archive_name for item in plan.files])

    def test_symlinked_files_are_not_followed(self) -> None:
        external = Path(self.temp.name) / "outside.txt"
        external.write_text("outside project\n", encoding="utf-8")
        link = self.root / "linked.txt"
        try:
            link.symlink_to(external)
        except (OSError, NotImplementedError):
            self.skipTest("Symbolic links are unavailable on this platform")

        destination = Path(self.temp.name) / "no_symlinks.zip"
        result = archive_directories(
            root=self.root,
            directories=[self.root],
            destination=destination,
            exclusions=(),
            respect_gitignore=False,
        )
        with zipfile.ZipFile(destination) as archive:
            names = archive.namelist()
        self.assertNotIn("linked.txt", names)
        self.assertGreaterEqual(result.skipped_files, 1)

    def test_selected_symlink_directory_is_rejected(self) -> None:
        target = self.root / "src"
        link = self.root / "source-link"
        try:
            link.symlink_to(target, target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("Symbolic links are unavailable on this platform")

        with self.assertRaisesRegex(ValueError, "symbolic link"):
            build_archive_plan(
                root=self.root,
                directories=[link],
                exclusions=(),
                respect_gitignore=False,
            )

    def test_failed_generation_does_not_replace_existing_archive(self) -> None:
        destination = Path(self.temp.name) / "existing.zip"
        destination.write_bytes(b"original archive contents")

        def fail_progress(_progress: object) -> None:
            raise RuntimeError("simulated interruption")

        with self.assertRaises(RuntimeError):
            archive_directories(
                root=self.root,
                directories=[self.root],
                destination=destination,
                exclusions=(),
                respect_gitignore=False,
                overwrite=True,
                progress_callback=fail_progress,
            )
        self.assertEqual(destination.read_bytes(), b"original archive contents")
        self.assertEqual(
            [
                path
                for path in destination.parent.iterdir()
                if path.name.startswith(".existing.zip.")
            ],
            [],
        )

    def test_progress_callback_reports_archive_work_and_totals(self) -> None:
        destination = Path(self.temp.name) / "progress.zip"
        events = []
        archive_directories(
            root=self.root,
            directories=[self.root],
            destination=destination,
            exclusions=(),
            respect_gitignore=False,
            progress_callback=events.append,
        )
        self.assertGreaterEqual(len(events), 2)
        self.assertTrue(any(event.current_file for event in events))
        self.assertEqual(events[-1].processed_files, events[-1].total_files)
        self.assertEqual(events[-1].percentage, 100.0)
        self.assertGreater(events[-1].total_size, 0)

    def test_existing_archive_is_not_overwritten_without_permission(self) -> None:
        destination = Path(self.temp.name) / "existing.zip"
        destination.write_bytes(b"keep me")
        with self.assertRaises(FileExistsError):
            archive_directories(
                root=self.root,
                directories=[self.root],
                destination=destination,
                exclusions=(),
                respect_gitignore=False,
                overwrite=False,
            )
        self.assertEqual(destination.read_bytes(), b"keep me")


if __name__ == "__main__":
    unittest.main()
