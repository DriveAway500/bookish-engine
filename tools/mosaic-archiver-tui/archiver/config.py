"""Central configuration for the project archiver."""

from __future__ import annotations

from dataclasses import dataclass, field


DEFAULT_EXCLUSIONS = frozenset(
    {
        ".git",
        "__pycache__",
        ".pytest_cache",
        ".mypy_cache",
        ".ruff_cache",
        "node_modules",
        "target",
        "dist",
        "build",
    }
)


@dataclass(slots=True)
class ArchiverConfig:
    """Settings shared by scanning and archive generation."""

    exclusions: frozenset[str] = field(default_factory=lambda: DEFAULT_EXCLUSIONS)
    ignore_hidden: bool = False
    respect_gitignore: bool = True
    compression_level: int = 6

    def __post_init__(self) -> None:
        if not 0 <= self.compression_level <= 9:
            raise ValueError("compression_level must be between 0 and 9")
