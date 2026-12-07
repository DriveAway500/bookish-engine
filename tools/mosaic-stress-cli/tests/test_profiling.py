from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from mosaic_stress.profiling import profile_project


class ProfilingTests(unittest.TestCase):
    def test_profiles_sizes_without_reading_content_by_default(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "one.md").write_text("# First\n\nalpha beta\n", encoding="utf-8")
            (root / "two.md").write_text("## Second\ngamma\n", encoding="utf-8")
            report = profile_project(root)
            self.assertEqual(report["summary"]["markdown_files"], 2)
            self.assertNotIn("content_metrics", report)

    def test_optional_content_metrics_count_words_and_headings(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "one.md").write_text("# First\n\nalpha beta\n", encoding="utf-8")
            report = profile_project(root, content_metrics=True)
            self.assertEqual(report["content_metrics"]["approximate_whitespace_word_count"], 4)
            self.assertEqual(report["content_metrics"]["heading_counts_by_level"]["1"], 1)


if __name__ == "__main__":
    unittest.main()
