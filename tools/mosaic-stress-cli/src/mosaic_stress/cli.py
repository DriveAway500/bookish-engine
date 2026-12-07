"""Command-line interface for Mosaic Stress CLI."""

from __future__ import annotations

import argparse
import json
import logging
import sys
from pathlib import Path
from typing import Sequence

from . import __version__
from .errors import MosaicStressError
from .generator import GenerationOptions, generate_project
from .inspection import format_report, inspect_project
from .profiles import BOOK_CORRUPTIONS, CORRUPTION_DESCRIPTIONS, PROFILES
from .profiling import format_profile, profile_project


def _configure_logging(level: str, log_file: str | None) -> None:
    handlers: list[logging.Handler] = [logging.StreamHandler(sys.stderr)]
    if log_file:
        destination = Path(log_file).expanduser()
        destination.parent.mkdir(parents=True, exist_ok=True)
        handlers.append(logging.FileHandler(destination, encoding="utf-8"))
    logging.basicConfig(
        level=getattr(logging, level.upper()),
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
        datefmt="%Y-%m-%dT%H:%M:%S",
        handlers=handlers,
        force=True,
    )


def _positive_or_zero(value: str) -> int:
    try:
        parsed = int(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError("must be an integer") from exc
    if parsed < 0:
        raise argparse.ArgumentTypeError("must be zero or greater")
    return parsed


def _positive(value: str) -> int:
    parsed = _positive_or_zero(value)
    if parsed == 0:
        raise argparse.ArgumentTypeError("must be greater than zero")
    return parsed


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="mosaic-stress",
        description=(
            "Generate deterministic MosaicPlus test projects, inject metadata faults, "
            "and inspect project metadata without modifying existing projects."
        ),
    )
    parser.add_argument("--version", action="version", version=f"mosaic-stress {__version__}")
    subparsers = parser.add_subparsers(dest="command", required=True)

    generate = subparsers.add_parser("generate", help="Generate a synthetic MosaicPlus project.")
    generate.add_argument("--output", "-o", required=True, help="New output directory; existing paths are never overwritten.")
    generate.add_argument("--profile", choices=sorted(PROFILES), default="standard")
    generate.add_argument("--seed", type=int, default=1, help="Deterministic random seed.")
    generate.add_argument("--folders", type=_positive_or_zero, help="Override the profile's generated folder count.")
    generate.add_argument("--depth", type=_positive, help="Override maximum author-folder depth (maximum 128).")
    generate.add_argument("--documents-per-folder", type=_positive_or_zero, help="Override Markdown files per generated folder.")
    generate.add_argument("--document-bytes", type=_positive_or_zero, help="Exact byte size of each generated Markdown file.")
    generate.add_argument("--document-style", choices=("plain", "rich-markdown", "unicode", "markdown-chaos"), default="rich-markdown")
    generate.add_argument("--extra-files-per-folder", type=_positive_or_zero, default=0, help="Add non-Markdown files (.txt, .json, .csv, .html, .bin) to each author folder.")
    generate.add_argument("--hidden-folders", type=_positive_or_zero, default=0, help="Add hidden root folders with Markdown files but no canvas metadata.")
    generate.add_argument("--symlinks-per-folder", type=_positive_or_zero, default=0, help="Add relative Markdown symlinks to each visible author folder; the app scan should not follow them.")
    generate.add_argument("--connections", type=_positive_or_zero, help="Connections per generated canvas; defaults to profile behavior.")
    generate.add_argument("--graph-shape", choices=("chain", "star", "branch", "merge", "random"))
    generate.add_argument("--shape", choices=("balanced", "deep", "wide"), help="Directory-tree generation strategy.")
    generate.add_argument(
        "--corruption", action="append", choices=sorted(CORRUPTION_DESCRIPTIONS),
        help="Add an isolated malformed canvas fixture. Repeat to add multiple cases. Overrides profile defaults.",
    )
    generate.add_argument(
        "--no-corruptions", action="store_true",
        help="Disable profile-provided corruption fixtures.",
    )
    generate.add_argument("--book-corruption", choices=sorted(BOOK_CORRUPTIONS), help="Corrupt the root book.json frontend schema fixture.")
    generate.add_argument(
        "--max-total-bytes", type=_positive, default=512 * 1024 * 1024,
        help="Maximum bytes written by the generator (default: 512 MiB).",
    )
    generate.add_argument(
        "--max-total-files", type=_positive, default=250_000,
        help="Maximum estimated generated-file count (default: 250,000).",
    )
    generate.add_argument("--git-init", action="store_true", help="Run git init in the generated project after generation.")
    generate.add_argument("--git-commits", type=_positive_or_zero, default=0, help="Create this many deterministic Git commits; implies --git-init (maximum 5,000).")
    generate.add_argument("--json", action="store_true", help="Print the generation summary as JSON.")
    generate.add_argument("--log-level", choices=("DEBUG", "INFO", "WARNING", "ERROR"), default="INFO")
    generate.add_argument("--log-file", help="Also write logs to this file.")

    inspect = subparsers.add_parser("inspect", help="Inspect a project and report metadata statistics.")
    inspect.add_argument("project", help="Project directory to inspect.")
    inspect.add_argument("--json", action="store_true", help="Print machine-readable JSON.")
    inspect.add_argument("--log-level", choices=("DEBUG", "INFO", "WARNING", "ERROR"), default="WARNING")
    inspect.add_argument("--log-file", help="Also write logs to this file.")

    validate = subparsers.add_parser("validate", help="Run advisory metadata validation; exit 1 when errors are found.")
    validate.add_argument("project", help="Project directory to validate.")
    validate.add_argument("--json", action="store_true", help="Print machine-readable JSON.")
    validate.add_argument("--log-level", choices=("DEBUG", "INFO", "WARNING", "ERROR"), default="WARNING")
    validate.add_argument("--log-file", help="Also write logs to this file.")

    profile = subparsers.add_parser("profile", help="Measure a Markdown corpus without printing its contents.")
    profile.add_argument("project", help="Project directory to profile.")
    profile.add_argument("--content-metrics", action="store_true", help="Also count approximate words and Markdown headings.")
    profile.add_argument("--top", type=_positive, default=10, help="Number of largest Markdown files to report (maximum 100).")
    profile.add_argument("--json", action="store_true", help="Print machine-readable JSON.")
    profile.add_argument("--log-level", choices=("DEBUG", "INFO", "WARNING", "ERROR"), default="WARNING")
    profile.add_argument("--log-file", help="Also write logs to this file.")

    profiles = subparsers.add_parser("profiles", help="List available generation profiles and corruption cases.")
    profiles.add_argument("--json", action="store_true", help="Print machine-readable JSON.")
    return parser


def _run_generate(args: argparse.Namespace) -> int:
    if args.corruption is not None and args.no_corruptions:
        raise MosaicStressError("Use either --corruption or --no-corruptions, not both.")
    if args.no_corruptions:
        corruptions: tuple[str, ...] | None = ()
    elif args.corruption is not None:
        corruptions = tuple(args.corruption)
    else:
        corruptions = None

    options = GenerationOptions(
        output=Path(args.output),
        profile=args.profile,
        seed=args.seed,
        folders=args.folders,
        depth=args.depth,
        documents_per_folder=args.documents_per_folder,
        document_bytes=args.document_bytes,
        document_style=args.document_style,
        extra_files_per_folder=args.extra_files_per_folder,
        hidden_folders=args.hidden_folders,
        symlinks_per_folder=args.symlinks_per_folder,
        connections=args.connections,
        graph_shape=args.graph_shape,
        shape=args.shape,
        corruptions=corruptions,
        book_corruption=args.book_corruption,
        max_total_bytes=args.max_total_bytes,
        max_total_files=args.max_total_files,
        git_init=args.git_init,
        git_commits=args.git_commits,
    )
    summary = generate_project(options)
    if args.json:
        print(json.dumps(summary.as_dict(), ensure_ascii=False, indent=2))
    else:
        print("MosaicPlus stress project generated")
        print("=" * 40)
        print(f"Output:              {summary.output}")
        print(f"Profile:             {summary.profile}")
        print(f"Seed:                {summary.seed}")
        print(f"Directories:         {summary.directories:,}")
        print(f"Markdown files:      {summary.markdown_files:,}")
        print(f"Other files:         {summary.other_files:,}")
        print(f"Symlinks:            {summary.symlinks:,}")
        print(f"Canvas files:        {summary.canvas_files:,}")
        print(f"Canvas pieces:       {summary.canvas_pieces:,}")
        print(f"Canvas connections:  {summary.canvas_connections:,}")
        print(f"Total written:       {summary.total_bytes:,} bytes")
        print(f"Git commits:         {summary.git_commits:,}")
        print(f"Manifest:            {summary.manifest}")
        if summary.corruption_cases:
            print("Corruption cases:    " + ", ".join(summary.corruption_cases))
    return 0


def _run_inspection(args: argparse.Namespace) -> int:
    report = inspect_project(Path(args.project))
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(format_report(report))
    if args.command == "validate" and not report["validation_ok"]:
        return 1
    return 0


def _run_profiles(as_json: bool) -> int:
    values = {
        "profiles": {
            name: profile.as_dict()
            for name, profile in sorted(PROFILES.items())
        },
        "canvas_corruptions": CORRUPTION_DESCRIPTIONS,
        "book_corruptions": BOOK_CORRUPTIONS,
    }
    if as_json:
        print(json.dumps(values, ensure_ascii=False, indent=2))
    else:
        print("Generation profiles")
        print("=" * 72)
        for name, profile in sorted(PROFILES.items()):
            print(f"{name:20} {profile.description}")
        print("\nCanvas corruption cases")
        for name, description in sorted(CORRUPTION_DESCRIPTIONS.items()):
            print(f"{name:28} {description}")
        print("\nBook corruption cases")
        for name, description in sorted(BOOK_CORRUPTIONS.items()):
            print(f"{name:28} {description}")
    return 0


def main(argv: Sequence[str] | None = None) -> int:
    parser = _build_parser()
    args = parser.parse_args(argv)
    try:
        if args.command == "profiles":
            return _run_profiles(args.json)
        _configure_logging(args.log_level, args.log_file)
        if args.command == "generate":
            return _run_generate(args)
        if args.command in {"inspect", "validate"}:
            return _run_inspection(args)
        if args.command == "profile":
            report = profile_project(
                Path(args.project), content_metrics=args.content_metrics, top=args.top
            )
            if args.json:
                print(json.dumps(report, ensure_ascii=False, indent=2))
            else:
                print(format_profile(report))
            return 0
        parser.error(f"Unknown command: {args.command}")
    except MosaicStressError as exc:
        logging.getLogger("mosaic_stress").error("%s", exc)
        return 2
    except OSError as exc:
        logging.getLogger("mosaic_stress").error("Filesystem operation failed: %s", exc)
        return 2
    except KeyboardInterrupt:
        logging.getLogger("mosaic_stress").warning("Operation cancelled by user.")
        return 130
    return 2
