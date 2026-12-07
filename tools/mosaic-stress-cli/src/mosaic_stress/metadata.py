"""MosaicPlus metadata builders and advisory validation helpers.

The Rust backend remains authoritative. This module only emits documented
on-disk structures and performs lightweight diagnostics for test fixtures.
"""

from __future__ import annotations

import json
import math
from pathlib import PurePosixPath
from typing import Any

CURRENT_CANVAS_SCHEMA_VERSION = 1
MAX_LOAD_BYTES = 5 * 1024 * 1024
MAX_SAFE_CONNECTION_ID = 1 << 53


def default_book_metadata() -> dict[str, Any]:
    return {
        "version": 2,
        "sourceFolder": "",
        "includeToc": True,
        "numberChapters": True,
    }


def make_canvas(
    folder_entries: list[str],
    *,
    connection_count: int | None = None,
    graph_shape: str = "chain",
    rng: Any,
) -> dict[str, Any]:
    """Build a valid schema-version-1 canvas for immediate child entries."""
    names = sorted(set(folder_entries))
    pieces: dict[str, dict[str, Any]] = {}
    for index, name in enumerate(names):
        column = index % 8
        row = index // 8
        pieces[name] = {
            "collapsed": False,
            "h": 168.0,
            "w": 264.0,
            "x": float(column * 320 + rng.randint(-48, 48)),
            "y": float(row * 220 + rng.randint(-48, 48)),
        }

    count = len(names)
    if connection_count is None:
        edge_count = max(0, count - 1)
    else:
        edge_count = max(0, connection_count)

    connections: list[dict[str, Any]] = []
    if count:
        for index in range(edge_count):
            if graph_shape == "chain":
                source = names[index % count]
                target = names[(index + 1) % count]
            elif graph_shape == "star":
                source = names[0]
                target = names[1 + (index % max(1, count - 1))] if count > 1 else names[0]
            elif graph_shape == "branch":
                source = names[index % max(1, count // 2)]
                target = names[count // 2 + (index % max(1, count - count // 2))]
            elif graph_shape == "merge":
                source = names[index % count]
                target = names[-1]
            elif graph_shape == "random":
                source = rng.choice(names)
                target = rng.choice(names)
            else:
                source = names[index % count]
                target = names[(index + 1) % count]
            connections.append({
                "id": index + 1,
                "from": source,
                "to": target,
                "label": "",
            })

    return {
        "connections": connections,
        "pieces": pieces,
        "schemaVersion": CURRENT_CANVAS_SCHEMA_VERSION,
        "viewState": {"panX": 0.0, "panY": 0.0, "zoom": 1.0},
    }


def encode_json(value: Any, *, allow_nan: bool = False) -> bytes:
    return (json.dumps(value, ensure_ascii=False, indent=2, allow_nan=allow_nan) + "\n").encode("utf-8")


def validate_relative_piece_path(value: str) -> str | None:
    """Return an advisory issue if a piece path is visibly unsafe or invalid."""
    if not isinstance(value, str) or not value:
        return "piece path must be a non-empty string"
    path = PurePosixPath(value)
    if path.is_absolute():
        return "piece path is absolute"
    if ".." in path.parts:
        return "piece path contains a parent-directory component"
    if "\\" in value:
        return "piece path contains a backslash; expected a POSIX project path"
    return None


def validate_canvas_object(value: Any, *, label: str = "canvas") -> list[str]:
    """Run advisory checks based on the documented Rust canvas contract."""
    issues: list[str] = []
    if not isinstance(value, dict):
        return [f"{label}: top-level JSON value must be an object"]

    version = value.get("schemaVersion")
    if isinstance(version, bool) or not isinstance(version, int):
        issues.append(f"{label}: schemaVersion must be an integer")
    elif version != CURRENT_CANVAS_SCHEMA_VERSION:
        issues.append(f"{label}: unsupported schemaVersion {version}; expected 1")

    pieces = value.get("pieces")
    if not isinstance(pieces, dict):
        issues.append(f"{label}: pieces must be an object")
        pieces = {}
    else:
        for path, layout in pieces.items():
            path_issue = validate_relative_piece_path(path)
            if path_issue:
                issues.append(f"{label}: piece {path!r}: {path_issue}")
            if not isinstance(layout, dict):
                issues.append(f"{label}: piece {path!r} layout must be an object")
                continue
            for field in ("x", "y", "w", "h"):
                number = layout.get(field)
                if isinstance(number, bool) or not isinstance(number, (int, float)):
                    issues.append(f"{label}: piece {path!r} field {field} must be numeric")
                elif not math.isfinite(float(number)):
                    issues.append(f"{label}: piece {path!r} field {field} must be finite")
                elif field in ("w", "h") and number <= 0:
                    issues.append(f"{label}: piece {path!r} field {field} must be positive")
            if not isinstance(layout.get("collapsed"), bool):
                issues.append(f"{label}: piece {path!r} field collapsed must be boolean")

    view = value.get("viewState")
    if not isinstance(view, dict):
        issues.append(f"{label}: viewState must be an object")
    else:
        for field in ("panX", "panY", "zoom"):
            number = view.get(field)
            if isinstance(number, bool) or not isinstance(number, (int, float)):
                issues.append(f"{label}: viewState.{field} must be numeric")
            elif not math.isfinite(float(number)):
                issues.append(f"{label}: viewState.{field} must be finite")
            elif field == "zoom" and number <= 0:
                issues.append(f"{label}: viewState.zoom must be positive")

    connections = value.get("connections")
    if not isinstance(connections, list):
        issues.append(f"{label}: connections must be an array")
    else:
        seen: set[int] = set()
        for index, connection in enumerate(connections):
            prefix = f"{label}: connection[{index}]"
            if not isinstance(connection, dict):
                issues.append(f"{prefix} must be an object")
                continue
            identifier = connection.get("id")
            if isinstance(identifier, bool) or not isinstance(identifier, int) or identifier < 0:
                issues.append(f"{prefix}.id must be an unsigned integer")
            else:
                if identifier >= MAX_SAFE_CONNECTION_ID:
                    issues.append(f"{prefix}.id exceeds the documented JavaScript-safe limit")
                if identifier in seen:
                    issues.append(f"{prefix}.id duplicates {identifier}")
                seen.add(identifier)
            for field in ("from", "to"):
                endpoint = connection.get(field)
                if not isinstance(endpoint, str):
                    issues.append(f"{prefix}.{field} must be a string")
                    continue
                path_issue = validate_relative_piece_path(endpoint)
                if path_issue:
                    issues.append(f"{prefix}.{field}: {path_issue}")
                if endpoint not in pieces:
                    issues.append(f"{prefix}.{field} references a piece not present on this canvas")
            if "label" in connection and not isinstance(connection["label"], str):
                issues.append(f"{prefix}.label must be a string")

    return issues


def validate_book_object(value: Any, *, label: str = "book.json") -> list[str]:
    """Advisory equivalent of the documented frontend Zod schema."""
    if not isinstance(value, dict):
        return [f"{label}: top-level JSON value must be an object"]
    issues: list[str] = []
    version = value.get("version")
    if isinstance(version, bool) or version not in (1, 2):
        issues.append(f"{label}: version must be 1 or 2")
    if "readingOrder" in value:
        order = value["readingOrder"]
        if not isinstance(order, list) or any(not isinstance(item, str) for item in order):
            issues.append(f"{label}: readingOrder must be an array of strings")
    if "sourceFolder" in value and value["sourceFolder"] is not None and not isinstance(value["sourceFolder"], str):
        issues.append(f"{label}: sourceFolder must be a string or null")
    for field in ("includeToc", "numberChapters"):
        if field in value and not isinstance(value[field], bool):
            issues.append(f"{label}: {field} must be a boolean")
    return issues
