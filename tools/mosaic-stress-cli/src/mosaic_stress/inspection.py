"""Read-only project inspection and advisory metadata validation."""

from __future__ import annotations

import json
import os
from pathlib import Path, PurePosixPath
from typing import Any

from .errors import InspectionError
from .metadata import MAX_LOAD_BYTES, validate_book_object, validate_canvas_object


def _is_canvas_metadata(relative: PurePosixPath) -> bool:
    parts = relative.parts
    if len(parts) < 3 or parts[0] != ".mosaicplus" or parts[1] != "canvases":
        return False
    if parts[-1] != ".canvas.json":
        return False
    folder_parts = parts[2:-1]
    return not any(part.startswith(".") for part in folder_parts)


def inspect_project(project_root: Path) -> dict[str, Any]:
    root = project_root.expanduser().absolute()
    if root.is_symlink():
        raise InspectionError("Project root must not be a symlink.")
    if not root.is_dir():
        raise InspectionError(f"Project directory does not exist: {root}")

    directories = 0
    files = 0
    markdown_files = 0
    symlinks = 0
    total_bytes = 0
    oversized_files: list[str] = []
    canvas_paths: list[Path] = []
    book_path: Path | None = None
    stack = [root]

    while stack:
        current = stack.pop()
        try:
            entries = sorted(os.scandir(current), key=lambda entry: entry.name)
        except OSError as exc:
            raise InspectionError(f"Cannot scan {current}: {exc}") from exc
        for entry in entries:
            path = Path(entry.path)
            relative = PurePosixPath(path.relative_to(root).as_posix())
            if entry.is_symlink():
                symlinks += 1
                continue
            if entry.is_dir(follow_symlinks=False):
                if entry.name == ".git" or entry.name.startswith(".mosaic-tmp-"):
                    continue
                directories += 1
                stack.append(path)
                continue
            if not entry.is_file(follow_symlinks=False):
                continue
            files += 1
            try:
                size = entry.stat(follow_symlinks=False).st_size
            except OSError:
                size = 0
            total_bytes += size
            if relative.suffix == ".md" and relative.parts[0] != ".mosaicplus":
                markdown_files += 1
            if size > MAX_LOAD_BYTES and (relative.suffix == ".md" or _is_canvas_metadata(relative) or relative.as_posix() == ".mosaicplus/book.json"):
                oversized_files.append(relative.as_posix())
            if relative.as_posix() == ".mosaicplus/book.json":
                book_path = path
            elif _is_canvas_metadata(relative):
                canvas_paths.append(path)

    diagnostics: list[dict[str, str]] = []
    canvas_reports: list[dict[str, Any]] = []
    total_pieces = 0
    total_connections = 0
    valid_canvas_count = 0

    for path in sorted(canvas_paths):
        relative = path.relative_to(root).as_posix()
        size = path.stat().st_size
        report: dict[str, Any] = {
            "path": relative,
            "size_bytes": size,
            "pieces": None,
            "connections": None,
            "valid_json": False,
            "issues": [],
        }
        if size > MAX_LOAD_BYTES:
            issue = f"{relative}: file exceeds the 5 MiB load limit; the store cannot parse its content"
            report["issues"].append(issue)
            diagnostics.append({"severity": "error", "message": issue})
            canvas_reports.append(report)
            continue
        try:
            value = json.loads(path.read_text(encoding="utf-8"))
            report["valid_json"] = True
            if isinstance(value, dict):
                report["pieces"] = len(value.get("pieces", {})) if isinstance(value.get("pieces"), dict) else None
                report["connections"] = len(value.get("connections", [])) if isinstance(value.get("connections"), list) else None
                total_pieces += report["pieces"] or 0
                total_connections += report["connections"] or 0
            issues = validate_canvas_object(value, label=relative)
            report["issues"].extend(issues)
            if issues:
                for issue in issues:
                    diagnostics.append({"severity": "error", "message": issue})
            else:
                valid_canvas_count += 1
        except (UnicodeDecodeError, json.JSONDecodeError, OSError) as exc:
            issue = f"{relative}: cannot parse JSON: {exc}"
            report["issues"].append(issue)
            diagnostics.append({"severity": "error", "message": issue})
        canvas_reports.append(report)

    book_report: dict[str, Any] | None = None
    if book_path:
        relative = book_path.relative_to(root).as_posix()
        size = book_path.stat().st_size
        book_report = {"path": relative, "size_bytes": size, "valid_json": False, "issues": []}
        if size > MAX_LOAD_BYTES:
            issue = f"{relative}: file exceeds the 5 MiB load limit"
            book_report["issues"].append(issue)
            diagnostics.append({"severity": "error", "message": issue})
        else:
            try:
                value = json.loads(book_path.read_text(encoding="utf-8"))
                book_report["valid_json"] = True
                issues = validate_book_object(value, label=relative)
                book_report["issues"].extend(issues)
                for issue in issues:
                    diagnostics.append({"severity": "error", "message": issue})
            except (UnicodeDecodeError, json.JSONDecodeError, OSError) as exc:
                issue = f"{relative}: cannot parse JSON: {exc}"
                book_report["issues"].append(issue)
                diagnostics.append({"severity": "error", "message": issue})
    else:
        diagnostics.append({"severity": "warning", "message": "No .mosaicplus/book.json file was found."})

    for relative in oversized_files:
        if relative not in {item["path"] for item in canvas_reports} and (not book_report or relative != book_report["path"]):
            diagnostics.append({
                "severity": "warning",
                "message": f"{relative}: exceeds the 5 MiB per-file load limit and is treated as non-text/read-only content.",
            })

    errors = sum(1 for item in diagnostics if item["severity"] == "error")
    warnings = sum(1 for item in diagnostics if item["severity"] == "warning")
    return {
        "project": str(root),
        "summary": {
            "directories": directories,
            "files": files,
            "markdown_files": markdown_files,
            "canvas_files": len(canvas_paths),
            "valid_canvases": valid_canvas_count,
            "canvas_pieces": total_pieces,
            "canvas_connections": total_connections,
            "symlinks_not_followed": symlinks,
            "total_bytes": total_bytes,
            "total_mib": round(total_bytes / (1024 * 1024), 3),
            "errors": errors,
            "warnings": warnings,
        },
        "book": book_report,
        "canvases": canvas_reports,
        "diagnostics": diagnostics,
        "validation_ok": errors == 0,
        "validation_note": (
            "Advisory validation based on the supplied metadata notes. "
            "It does not replace Rust serde/ProjectPath validation or frontend Zod validation."
        ),
    }


def format_report(report: dict[str, Any]) -> str:
    summary = report["summary"]
    lines = [
        f"MosaicPlus project: {report['project']}",
        "=" * 72,
        f"Directories:          {summary['directories']:,}",
        f"Files:                {summary['files']:,}",
        f"Markdown files:       {summary['markdown_files']:,}",
        f"Canvas metadata:      {summary['canvas_files']:,}",
        f"Valid canvases:       {summary['valid_canvases']:,}",
        f"Canvas pieces:        {summary['canvas_pieces']:,}",
        f"Canvas connections:   {summary['canvas_connections']:,}",
        f"Symlinks not followed:{summary['symlinks_not_followed']:>8,}",
        f"Total size:           {summary['total_mib']:,.3f} MiB",
        f"Errors / warnings:    {summary['errors']} / {summary['warnings']}",
        "",
    ]
    if report["book"]:
        lines.append(f"Book metadata: {report['book']['path']} ({report['book']['size_bytes']:,} bytes)")
    if report["canvases"]:
        lines.append("Canvas files:")
        for item in report["canvases"]:
            status = "OK" if not item["issues"] else f"ISSUES: {len(item['issues'])}"
            lines.append(
                f"  {item['path']} | pieces={item['pieces']} | connections={item['connections']} | {status}"
            )
    if report["diagnostics"]:
        lines.extend(["", "Diagnostics:"])
        for item in report["diagnostics"]:
            lines.append(f"  [{item['severity'].upper()}] {item['message']}")
    lines.extend(["", "Validation: " + ("PASS" if report["validation_ok"] else "FAIL")])
    lines.append(report["validation_note"])
    return "\n".join(lines)
