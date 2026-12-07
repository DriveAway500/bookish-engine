"""A standard-library .gitignore matcher.

This intentionally implements the commonly used Git ignore semantics without
an external dependency. The matcher is isolated so it can be replaced by a
fully Git-compatible implementation later if required.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Iterable


@dataclass(frozen=True, slots=True)
class GitIgnoreRule:
    base: PurePosixPath
    pattern: str
    negated: bool
    directory_only: bool
    basename_only: bool
    regex: re.Pattern[str]

    def matches(self, relative_path: PurePosixPath, *, is_dir: bool) -> bool:
        try:
            relative_to_base = relative_path.relative_to(self.base)
        except ValueError:
            return False

        parts = relative_to_base.parts
        if not parts:
            return False

        # An ignored directory also ignores all descendants. Match each path
        # prefix so this works even when the caller asks about a file deep in it.
        for index in range(1, len(parts) + 1):
            candidate_parts = parts[:index]
            candidate_is_dir = index < len(parts) or is_dir
            if self.directory_only and not candidate_is_dir:
                continue

            if self.basename_only:
                candidate = candidate_parts[-1]
            else:
                candidate = PurePosixPath(*candidate_parts).as_posix()

            if self.regex.fullmatch(candidate):
                return True
        return False


def _glob_to_regex(pattern: str) -> re.Pattern[str]:
    """Translate Git-style wildcards while keeping ``*`` inside one segment."""

    result: list[str] = ["^"]
    index = 0
    while index < len(pattern):
        char = pattern[index]
        if char == "\\" and index + 1 < len(pattern):
            index += 1
            result.append(re.escape(pattern[index]))
        elif char == "*":
            if index + 1 < len(pattern) and pattern[index + 1] == "*":
                index += 2
                if index < len(pattern) and pattern[index] == "/":
                    # **/ also matches the empty prefix.
                    result.append("(?:.*/)?")
                    index += 1
                else:
                    result.append(".*")
                continue
            result.append("[^/]*")
        elif char == "?":
            result.append("[^/]")
        elif char == "[":
            end = pattern.find("]", index + 1)
            if end == -1:
                result.append(r"\[")
            else:
                character_class = pattern[index + 1 : end]
                if character_class.startswith("!"):
                    character_class = "^" + character_class[1:]
                elif character_class.startswith("^"):
                    character_class = "\\" + character_class
                result.append("[" + character_class + "]")
                index = end
        else:
            result.append(re.escape(char))
        index += 1
    result.append("$")
    return re.compile("".join(result))


def _strip_unescaped_trailing_spaces(line: str) -> str:
    while line.endswith(" "):
        backslashes = 0
        position = len(line) - 2
        while position >= 0 and line[position] == "\\":
            backslashes += 1
            position -= 1
        if backslashes % 2:
            break
        line = line[:-1]
    return line


def _unescape_leading_character(pattern: str) -> str:
    if pattern.startswith(r"\#") or pattern.startswith(r"\!"):
        return pattern[1:]
    return pattern


def parse_gitignore(
    text: str,
    base: PurePosixPath = PurePosixPath("."),
    *,
    warnings: list[str] | None = None,
) -> list[GitIgnoreRule]:
    """Parse a .gitignore file into ordered rules relative to ``base``.

    Malformed wildcard expressions are skipped and optionally reported rather
    than aborting the entire project scan.
    """

    rules: list[GitIgnoreRule] = []
    for raw_line in text.splitlines():
        line = _strip_unescaped_trailing_spaces(raw_line)
        if not line:
            continue
        if line.startswith("#"):
            continue

        negated = line.startswith("!") and not line.startswith(r"\!")
        if negated:
            line = line[1:]
        line = _unescape_leading_character(line)
        if not line:
            continue

        directory_only = line.endswith("/")
        if directory_only:
            line = line.rstrip("/")
        if not line:
            continue

        anchored = line.startswith("/")
        if anchored:
            line = line.lstrip("/")

        basename_only = not anchored and "/" not in line
        try:
            regex = _glob_to_regex(line)
        except re.error as exc:
            if warnings is not None:
                warnings.append(f"Invalid .gitignore pattern {line!r} in {base}: {exc}")
            continue
        rules.append(
            GitIgnoreRule(
                base=base,
                pattern=line,
                negated=negated,
                directory_only=directory_only,
                basename_only=basename_only,
                regex=regex,
            )
        )
    return rules


def load_local_gitignore(
    directory: Path,
    relative_directory: PurePosixPath,
    inherited_rules: list[GitIgnoreRule],
    *,
    warnings: list[str] | None = None,
) -> list[GitIgnoreRule]:
    """Extend inherited rules with the ``.gitignore`` in ``directory``."""

    rules = list(inherited_rules)
    ignore_file = directory / ".gitignore"
    try:
        if ignore_file.is_symlink() or not ignore_file.is_file():
            return rules
        content = ignore_file.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        if warnings is not None:
            warnings.append(f"Cannot read {ignore_file}: {exc}")
        return rules
    rules.extend(parse_gitignore(content, relative_directory, warnings=warnings))
    return rules


def is_ignored(
    relative_path: PurePosixPath,
    *,
    is_dir: bool,
    rules: Iterable[GitIgnoreRule],
) -> bool:
    """Return whether a path is ignored by the applicable ordered rules."""

    ignored = False
    for rule in rules:
        if rule.matches(relative_path, is_dir=is_dir):
            ignored = not rule.negated
    return ignored

