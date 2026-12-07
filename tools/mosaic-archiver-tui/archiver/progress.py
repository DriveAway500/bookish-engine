"""Formatting helpers for progress and final archive reports."""

from __future__ import annotations

import shutil

from .archive import ArchiveProgress, ArchiveResult


_progress_display_started = False


def format_size(size: int) -> str:
    value = float(max(0, size))
    for unit in ("B", "KB", "MB", "GB", "TB"):
        if value < 1024.0 or unit == "TB":
            return f"{value:.1f} {unit}"
        value /= 1024.0
    return f"{value:.1f} TB"


def render_progress(progress: ArchiveProgress) -> None:
    """Render a compact two-line progress display, updating it in place."""

    global _progress_display_started

    width = max(30, shutil.get_terminal_size(fallback=(100, 24)).columns)
    bar_width = 16
    filled = int(bar_width * progress.percentage / 100.0)
    bar = "=" * filled + "-" * (bar_width - filled)
    current = progress.current_file or "Finalizing archive"
    prefix = "Current: "
    if len(current) + len(prefix) > width:
        current = "…" + current[-(width - len(prefix) - 1) :]

    current_line = prefix + current
    progress_line = (
        f"[{bar}] {progress.percentage:6.2f}% | "
        f"Files {progress.processed_files}/{progress.total_files} | "
        f"{format_size(progress.original_size)}/{format_size(progress.total_size)} | "
        f"Skip {progress.skipped_files} | Err {progress.error_count}"
    )
    if len(progress_line) > width:
        progress_line = progress_line[: width - 1]

    if _progress_display_started:
        # The cursor is on the second line. Move to the first line and replace
        # both rows without adding one terminal line per processed file.
        print("\033[1A\r\033[2K", end="")
    print("\r\033[2K" + current_line)
    print("\r\033[2K" + progress_line, end="", flush=True)
    _progress_display_started = bool(progress.current_file)


def print_result(result: ArchiveResult) -> None:
    print("\n" + "=" * 56)
    print("                  ARCHIVE COMPLETED")
    print("=" * 56)
    print(f"Archive: {result.destination.name}")
    print(f"Files archived: {result.files_archived} / {result.total_files}")
    print(f"Files skipped: {result.skipped_files}")
    print(f"Errors: {len(result.errors)}")
    print(f"Original size: {format_size(result.original_size)}")
    print(f"Archive size: {format_size(result.archive_size)}")
    print(f"Compression ratio: {result.compression_ratio:.2f}%")
    print(f"Output: {result.destination}")
    print("=" * 56)

    if result.errors:
        print("\nErrors and warnings:")
        for error in result.errors:
            print(f"  - {error}")
