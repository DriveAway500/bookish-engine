from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from mosaic_stress.errors import GenerationError
from mosaic_stress.generator import GenerationOptions, generate_project
from mosaic_stress.inspection import inspect_project


class GeneratorTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.base = Path(self.temp.name)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def test_standard_profile_generates_valid_metadata(self) -> None:
        output = self.base / "standard"
        summary = generate_project(GenerationOptions(output=output, seed=17, profile="standard"))
        report = inspect_project(output)
        self.assertTrue(report["validation_ok"], report["diagnostics"])
        self.assertGreater(summary.canvas_files, 0)
        self.assertTrue((output / ".mosaicplus" / "book.json").is_file())
        self.assertTrue((output / ".mosaicplus" / "stress-manifest.json").is_file())

    def test_supplied_templates_are_materialized_and_valid(self) -> None:
        for profile in ("dogfooding", "expanded"):
            output = self.base / profile
            summary = generate_project(GenerationOptions(output=output, profile=profile, seed=1))
            report = inspect_project(output)
            self.assertTrue(report["validation_ok"], report["diagnostics"])
            self.assertGreater(summary.markdown_files, 0)
            self.assertGreater(summary.canvas_files, 1)

    def test_extra_files_are_created_but_not_added_to_canvas_pieces(self) -> None:
        output = self.base / "extra-files"
        summary = generate_project(GenerationOptions(
            output=output,
            folders=1,
            depth=1,
            documents_per_folder=1,
            extra_files_per_folder=5,
            corruptions=(),
        ))
        self.assertEqual(summary.other_files, 10)
        self.assertTrue((output / "extra_0001.txt").is_file())
        self.assertTrue((output / "folder_00001" / "extra_0002.json").is_file())
        root_canvas = json.loads((output / ".mosaicplus/canvases/.canvas.json").read_text())
        self.assertNotIn("extra_0001.txt", root_canvas["pieces"])
        self.assertTrue(inspect_project(output)["validation_ok"])

    def test_hidden_folders_and_symlinks_are_not_canvas_nodes(self) -> None:
        output = self.base / "filesystem-anomalies"
        summary = generate_project(GenerationOptions(
            output=output,
            folders=2,
            depth=1,
            documents_per_folder=1,
            hidden_folders=3,
            symlinks_per_folder=2,
            corruptions=(),
        ))
        self.assertEqual(summary.symlinks, 6)
        report = inspect_project(output)
        self.assertEqual(report["summary"]["symlinks_not_followed"], 6)
        self.assertEqual(report["summary"]["markdown_files"], 6)
        self.assertFalse((output / ".mosaicplus/canvases/.hidden_fixture_00001/.canvas.json").exists())
        self.assertTrue(report["validation_ok"])

    def test_document_styles_generate_exact_configured_size(self) -> None:
        for style in ("plain", "rich-markdown", "unicode", "markdown-chaos"):
            output = self.base / style
            generate_project(GenerationOptions(
                output=output,
                folders=0,
                documents_per_folder=1,
                document_bytes=2048,
                document_style=style,
                corruptions=(),
            ))
            document = output / "document_0001.md"
            self.assertEqual(document.stat().st_size, 2048)
            self.assertTrue(document.read_bytes().startswith(b"# Root"))

    def test_corruption_fixtures_are_detected(self) -> None:
        output = self.base / "corrupt"
        generate_project(GenerationOptions(
            output=output,
            profile="standard",
            folders=0,
            documents_per_folder=3,
            corruptions=("malformed-json", "dangling-reference", "unsupported-version"),
        ))
        report = inspect_project(output)
        self.assertFalse(report["validation_ok"])
        self.assertGreaterEqual(report["summary"]["errors"], 3)

    def test_template_profile_accepts_additional_corruption_case(self) -> None:
        output = self.base / "dogfooding-corrupt"
        summary = generate_project(GenerationOptions(
            output=output,
            profile="dogfooding",
            corruptions=("malformed-json",),
        ))
        self.assertEqual(summary.corruption_cases, ["malformed-json"])
        self.assertFalse(inspect_project(output)["validation_ok"])

    def test_book_corruption_is_detected(self) -> None:
        output = self.base / "bad-book"
        generate_project(GenerationOptions(
            output=output,
            folders=0,
            documents_per_folder=0,
            corruptions=(),
            book_corruption="invalid-version",
        ))
        report = inspect_project(output)
        self.assertFalse(report["validation_ok"])

    def test_existing_output_is_never_overwritten(self) -> None:
        output = self.base / "existing"
        output.mkdir()
        sentinel = output / "keep.txt"
        sentinel.write_text("keep", encoding="utf-8")
        with self.assertRaises(GenerationError):
            generate_project(GenerationOptions(output=output))
        self.assertEqual(sentinel.read_text(encoding="utf-8"), "keep")

    def test_seed_is_reproducible(self) -> None:
        first = self.base / "first"
        second = self.base / "second"
        generate_project(GenerationOptions(output=first, seed=123, folders=4, depth=2))
        generate_project(GenerationOptions(output=second, seed=123, folders=4, depth=2))
        files_a = sorted(path.relative_to(first).as_posix() for path in first.rglob("*") if path.is_file())
        files_b = sorted(path.relative_to(second).as_posix() for path in second.rglob("*") if path.is_file())
        self.assertEqual(files_a, files_b)
        for relative in files_a:
            self.assertEqual((first / relative).read_bytes(), (second / relative).read_bytes())

    @unittest.skipUnless(shutil.which("git"), "git is not installed")
    def test_git_history_has_requested_commit_count_and_is_reproducible(self) -> None:
        first = self.base / "git-first"
        second = self.base / "git-second"
        for output in (first, second):
            generate_project(GenerationOptions(
                output=output,
                profile="standard",
                folders=0,
                documents_per_folder=1,
                git_commits=3,
            ))
        def commit_hashes(path: Path) -> list[str]:
            result = subprocess.run(
                ["git", "-C", str(path), "log", "--format=%H"],
                check=True, capture_output=True, text=True,
            )
            return result.stdout.splitlines()
        self.assertEqual(len(commit_hashes(first)), 3)
        self.assertEqual(commit_hashes(first), commit_hashes(second))

    def test_byte_budget_stops_generation(self) -> None:
        output = self.base / "too-large"
        with self.assertRaises(GenerationError):
            generate_project(GenerationOptions(
                output=output,
                folders=1,
                documents_per_folder=10,
                document_bytes=1024,
                max_total_bytes=100,
            ))
        self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
