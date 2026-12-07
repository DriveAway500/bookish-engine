"""Filesystem traversal used to build the selectable directory tree."""

from __future__ import annotations

import os
from pathlib import Path, PurePosixPath

from .exclusions import ExclusionMatcher
from .gitignore import GitIgnoreRule, is_ignored, load_local_gitignore
from .tree_index import DirectoryIndex, DirectoryNode



def scan_directories(
    root: Path,
    matcher: ExclusionMatcher,
    *,
    respect_gitignore: bool = True,
) -> tuple[DirectoryIndex, list[str]]:
    """Scan visible/selectable directories, assigning stable numeric IDs.

    Hidden directories are included unless ``matcher`` was configured to
    ignore them. Symlinked directories are never followed.
    """

    root = root.expanduser().resolve(strict=True)
    if not root.is_dir():
        raise NotADirectoryError(root)

    index = DirectoryIndex(root)
    warnings: list[str] = []

    def visit(node: DirectoryNode, inherited_rules: list[GitIgnoreRule]) -> None:
        rules = (
            load_local_gitignore(
                node.path,
                node.relative_path,
                inherited_rules,
                warnings=warnings,
            )
            if respect_gitignore
            else list(inherited_rules)
        )
        try:
            with os.scandir(node.path) as iterator:
                entries = sorted(iterator, key=lambda entry: (entry.name.casefold(), entry.name))
        except OSError as exc:
            warnings.append(f"Cannot read directory {node.path}: {exc}")
            return

        for entry in entries:
            try:
                if entry.is_symlink() or not entry.is_dir(follow_symlinks=False):
                    continue
            except OSError as exc:
                warnings.append(f"Cannot inspect {entry.path}: {exc}")
                continue

            path = Path(entry.path)
            relative = PurePosixPath(path.relative_to(root).as_posix())
            if matcher.is_excluded(relative, is_dir=True):
                continue
            if respect_gitignore and is_ignored(relative, is_dir=True, rules=rules):
                continue

            child = index.add_directory(node, path)
            visit(child, rules)

    visit(index.root_node, [])
    return index, warnings
