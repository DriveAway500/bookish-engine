"""Interactive terminal interface for the archiver."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from .archive import archive_directories
from .config import ArchiverConfig
from .exclusions import ExclusionMatcher
from .progress import print_result, render_progress
from .scanner import scan_directories
from .tree_index import DirectoryIndex, DirectoryNode


BANNER = "=" * 56 + "\n                  MOSAICPLUS ARCHIVER\n" + "=" * 56


def _ask_yes_no(prompt: str, default: bool) -> bool:
    suffix = "[Y/n]" if default else "[y/N]"
    while True:
        answer = input(f"{prompt} {suffix}: ").strip().lower()
        if not answer:
            return default
        if answer in {"y", "yes", "s", "sim"}:
            return True
        if answer in {"n", "no", "nao", "não"}:
            return False
        print("Please answer y or n.")


def _ask_selection(index: DirectoryIndex) -> list[DirectoryNode]:
    while True:
        raw = input("\nSelection (IDs separated by commas): ")
        try:
            selected = index.parse_selection(raw)
        except ValueError as exc:
            print(f"Invalid selection: {exc}")
            continue
        print("Selected:")
        for node in selected:
            relative = "." if node.identifier == 0 else node.relative_path.as_posix()
            print(f"  [{node.identifier}] {relative}")
        return selected


def _safe_filename(value: str) -> str:
    value = value.strip()
    if value.lower().endswith(".zip"):
        value = value[:-4]
    value = re.sub(r"[^A-Za-z0-9._-]+", "_", value).strip("._")
    return (value or "mosaicplus_archive") + ".zip"


def _suggest_archive_name(root: Path, selected: list[DirectoryNode]) -> str:
    project = re.sub(r"[^A-Za-z0-9._-]+", "_", root.name).strip("._").lower()
    project = project or "project"
    if len(selected) == 1 and selected[0].identifier == 0:
        suffix = "full_project"
    elif len(selected) == 1:
        suffix = re.sub(r"[^A-Za-z0-9._-]+", "_", selected[0].name).strip("._").lower()
        suffix = suffix or "directory"
    else:
        suffix = "selection"
    return f"{project}_{suffix}.zip"


def _resolve_output_directory(raw: str, root: Path) -> Path:
    output = Path(raw).expanduser()
    if not output.is_absolute():
        output = root / output
    output.mkdir(parents=True, exist_ok=True)
    if not output.is_dir():
        raise NotADirectoryError(output)
    return output.resolve()


def _choose_destination(output_directory: Path, suggested_name: str) -> tuple[Path, bool]:
    while True:
        raw_name = input(f"Archive filename [{suggested_name}]: ").strip()
        filename = _safe_filename(raw_name or suggested_name)
        destination = output_directory / filename
        if destination.is_dir():
            print(f"An archive cannot replace a directory: {destination}")
            continue
        if not destination.exists():
            return destination, False
        overwrite = _ask_yes_no(f"{destination} already exists. Overwrite it?", False)
        if overwrite:
            return destination, True
        print("Choose a different archive filename.")


def run(args: argparse.Namespace) -> int:
    root = Path(args.root).expanduser().resolve()
    if not root.exists():
        print(f"Project root does not exist: {root}", file=sys.stderr)
        return 2
    if not root.is_dir():
        print(f"Project root is not a directory: {root}", file=sys.stderr)
        return 2

    exclusions = set(ArchiverConfig().exclusions)
    exclusions.update(args.exclude or [])
    config = ArchiverConfig(
        exclusions=frozenset(exclusions),
        ignore_hidden=args.ignore_hidden,
        respect_gitignore=not args.no_gitignore,
    )

    print(BANNER)
    print(f"\nProject root: {root}")
    print("\nFILTER OPTIONS")
    ignore_hidden = _ask_yes_no("Ignore hidden files and directories?", config.ignore_hidden)
    respect_gitignore = _ask_yes_no("Respect .gitignore files?", config.respect_gitignore)
    extra_exclusions = input(
        "Additional exclusions (comma-separated, optional): "
    ).strip()
    if extra_exclusions:
        config.exclusions = frozenset(
            set(config.exclusions).union(
                item.strip() for item in extra_exclusions.split(",") if item.strip()
            )
        )

    print("\nScanning directory structure...")
    matcher = ExclusionMatcher(config.exclusions, ignore_hidden=ignore_hidden)
    try:
        index, warnings = scan_directories(
            root,
            matcher,
            respect_gitignore=respect_gitignore,
        )
    except OSError as exc:
        print(f"Cannot scan project root: {exc}", file=sys.stderr)
        return 2

    print("\nDIRECTORY TREE\n")
    print(index.render())
    if warnings:
        print(f"\nScan warnings: {len(warnings)}")
        for warning in warnings:
            print(f"  - {warning}")

    print("\n" + "-" * 56)
    print("SELECTION")
    print("Enter directory IDs separated by commas.")
    print("Enter 0 to select the entire project.")
    print("Overlapping selections are collapsed automatically.")
    selected = _ask_selection(index)

    raw_output = input(
        "Output directory [ENTER for project root; relative paths use project root]: "
    ).strip()
    try:
        output_directory = _resolve_output_directory(raw_output or str(root), root)
    except OSError as exc:
        print(f"Invalid output directory: {exc}", file=sys.stderr)
        return 2

    suggested_name = _suggest_archive_name(root, selected)
    destination, overwrite = _choose_destination(output_directory, suggested_name)

    print("\n" + "=" * 56)
    print("                       ARCHIVING")
    print("=" * 56)
    print(f"Output: {destination}")

    try:
        result = archive_directories(
            root=root,
            directories=[node.path for node in selected],
            destination=destination,
            exclusions=config.exclusions,
            ignore_hidden=ignore_hidden,
            respect_gitignore=respect_gitignore,
            compression_level=config.compression_level,
            overwrite=overwrite,
            progress_callback=render_progress,
        )
    except KeyboardInterrupt:
        print("\nArchive generation interrupted. Temporary output was removed.", file=sys.stderr)
        return 130
    except Exception as exc:
        print(f"\nArchive generation failed: {exc}", file=sys.stderr)
        return 1

    print_result(result)
    return 0 if not result.errors else 1


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="mosaicplus-archiver",
        description="Create filtered ZIP archives from a project directory tree.",
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=Path.cwd(),
        help="Project root to scan (default: current working directory).",
    )
    parser.add_argument(
        "--exclude",
        action="append",
        default=[],
        help="Add an exclusion name or project-relative glob; may be repeated.",
    )
    parser.add_argument(
        "--ignore-hidden",
        action="store_true",
        help="Default the hidden-file/directory prompt to yes.",
    )
    parser.add_argument(
        "--no-gitignore",
        action="store_true",
        help="Default .gitignore processing to disabled.",
    )
    return parser


def main() -> int:
    try:
        return run(build_parser().parse_args())
    except EOFError:
        print("\nInput stream closed. No further action was taken.", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("\nCancelled. No archive was generated.", file=sys.stderr)
        return 130
