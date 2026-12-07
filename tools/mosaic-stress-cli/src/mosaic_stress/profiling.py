"""Aggregate Markdown corpus profiling without printing document content."""

from __future__ import annotations

import os
import re
import statistics
from pathlib import Path
from typing import Any

from .errors import InspectionError

_HEADING_RE = re.compile(r"^ {0,3}(#{1,6})(?:\s|$)")


def _percentile(values: list[int], percentile: float) -> int:
    if not values:
        return 0
    ordered = sorted(values)
    position = (len(ordered) - 1) * percentile
    lower = int(position)
    upper = min(lower + 1, len(ordered) - 1)
    fraction = position - lower
    return int(ordered[lower] * (1 - fraction) + ordered[upper] * fraction)


def profile_project(project_root: Path, *, content_metrics: bool = False, top: int = 10) -> dict[str, Any]:
    root = project_root.expanduser().absolute()
    if root.is_symlink():
        raise InspectionError("Project root must not be a symlink.")
    if not root.is_dir():
        raise InspectionError(f"Project directory does not exist: {root}")
    if top < 1 or top > 100:
        raise InspectionError("The largest-file limit must be between 1 and 100.")

    records: list[dict[str, Any]] = []
    total_words = 0
    heading_counts = {str(level): 0 for level in range(1, 7)}
    invalid_utf8_files: list[str] = []
    symlink_count = 0
    stack = [root]

    while stack:
        current = stack.pop()
        try:
            entries = sorted(os.scandir(current), key=lambda entry: entry.name)
        except OSError as exc:
            raise InspectionError(f"Cannot scan {current}: {exc}") from exc
        for entry in entries:
            if entry.is_symlink():
                symlink_count += 1
                continue
            path = Path(entry.path)
            if entry.is_dir(follow_symlinks=False):
                if entry.name == ".git" or entry.name.startswith(".mosaic-tmp-"):
                    continue
                stack.append(path)
                continue
            if not entry.is_file(follow_symlinks=False):
                continue
            relative = path.relative_to(root).as_posix()
            if not relative.endswith(".md") or relative.startswith(".mosaicplus/"):
                continue
            try:
                size = entry.stat(follow_symlinks=False).st_size
            except OSError as exc:
                raise InspectionError(f"Cannot stat Markdown file {relative}: {exc}") from exc
            record: dict[str, Any] = {"path": relative, "size_bytes": size}
            records.append(record)

            if content_metrics:
                try:
                    with path.open("r", encoding="utf-8", errors="strict") as handle:
                        for line in handle:
                            total_words += len(line.split())
                            match = _HEADING_RE.match(line)
                            if match:
                                heading_counts[str(len(match.group(1)))] += 1
                except UnicodeDecodeError:
                    invalid_utf8_files.append(relative)
                    with path.open("r", encoding="utf-8", errors="replace") as handle:
                        for line in handle:
                            total_words += len(line.split())
                            match = _HEADING_RE.match(line)
                            if match:
                                heading_counts[str(len(match.group(1)))] += 1
                except OSError as exc:
                    raise InspectionError(f"Cannot read Markdown file {relative}: {exc}") from exc

    sizes = [item["size_bytes"] for item in records]
    total_bytes = sum(sizes)
    largest = sorted(records, key=lambda item: (-item["size_bytes"], item["path"]))[:top]
    result: dict[str, Any] = {
        "project": str(root),
        "summary": {
            "markdown_files": len(records),
            "total_bytes": total_bytes,
            "total_mib": round(total_bytes / (1024 * 1024), 3),
            "size_bytes": {
                "minimum": min(sizes, default=0),
                "median": int(statistics.median(sizes)) if sizes else 0,
                "p90": _percentile(sizes, 0.90),
                "p95": _percentile(sizes, 0.95),
                "maximum": max(sizes, default=0),
            },
            "symlinks_not_followed": symlink_count,
        },
        "largest_files": largest,
        "content_metrics_collected": content_metrics,
        "privacy_note": "Document text is never included in this report.",
    }
    if content_metrics:
        result["content_metrics"] = {
            "approximate_whitespace_word_count": total_words,
            "heading_counts_by_level": heading_counts,
            "files_with_invalid_utf8": invalid_utf8_files,
            "note": "Words are counted by whitespace; this is an approximate corpus metric.",
        }
    return result


def format_profile(report: dict[str, Any]) -> str:
    summary = report["summary"]
    sizes = summary["size_bytes"]
    lines = [
        f"Markdown corpus: {report['project']}",
        "=" * 72,
        f"Markdown files:  {summary['markdown_files']:,}",
        f"Total bytes:     {summary['total_bytes']:,} ({summary['total_mib']:.3f} MiB)",
        f"Minimum size:    {sizes['minimum']:,} bytes",
        f"Median size:     {sizes['median']:,} bytes",
        f"90th percentile: {sizes['p90']:,} bytes",
        f"95th percentile: {sizes['p95']:,} bytes",
        f"Maximum size:    {sizes['maximum']:,} bytes",
        f"Symlinks skipped:{summary['symlinks_not_followed']:>8,}",
        "",
        "Largest files:",
    ]
    for item in report["largest_files"]:
        lines.append(f"  {item['size_bytes']:>12,}  {item['path']}")
    if report.get("content_metrics"):
        metrics = report["content_metrics"]
        lines.extend([
            "",
            "Content metrics:",
            f"  Approximate words: {metrics['approximate_whitespace_word_count']:,}",
            f"  Heading counts:   {metrics['heading_counts_by_level']}",
            f"  Invalid UTF-8:    {len(metrics['files_with_invalid_utf8'])} file(s)",
        ])
    lines.extend(["", report["privacy_note"]])
    return "\n".join(lines)
