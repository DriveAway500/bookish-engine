"""Explicit and hidden-path exclusion matching."""

from __future__ import annotations

import fnmatch
from pathlib import PurePosixPath
from typing import Iterable


class ExclusionMatcher:
    """Match explicit names/paths and optionally hidden path components.

    A rule without a slash matches a path component at any depth. A rule with
    a slash is matched against project-relative paths and their parent paths.
    Shell-style wildcards are supported through :mod:`fnmatch`.
    """

    def __init__(
        self,
        rules: Iterable[str] = (),
        *,
        ignore_hidden: bool = False,
    ) -> None:
        self.rules = tuple(
            self._normalize_rule(rule) for rule in rules if str(rule).strip()
        )
        self.ignore_hidden = ignore_hidden

    @staticmethod
    def _normalize_rule(rule: str) -> str:
        normalized = str(rule).strip().replace("\\", "/")
        while normalized.startswith("./"):
            normalized = normalized[2:]
        return normalized.strip("/")

    def is_excluded(self, relative_path: PurePosixPath, *, is_dir: bool) -> bool:
        parts = relative_path.parts
        if self.ignore_hidden and any(part.startswith(".") for part in parts):
            return True

        for rule in self.rules:
            if "/" not in rule:
                if any(fnmatch.fnmatchcase(part, rule) for part in parts):
                    return True
                continue

            # A matching directory excludes its entire subtree. Checking each
            # prefix also gives path rules the expected directory behavior.
            for index in range(1, len(parts) + 1):
                candidate = PurePosixPath(*parts[:index]).as_posix()
                if fnmatch.fnmatchcase(candidate, rule):
                    return True
        return False
