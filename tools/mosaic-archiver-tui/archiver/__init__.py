"""Reusable project directory archiver."""

from .archive import (
    ArchiveFile,
    ArchivePlan,
    ArchiveProgress,
    ArchiveResult,
    archive_directories,
    build_archive_plan,
)
from .config import ArchiverConfig, DEFAULT_EXCLUSIONS
from .exclusions import ExclusionMatcher
from .gitignore import GitIgnoreRule, is_ignored, parse_gitignore
from .scanner import scan_directories
from .tree_index import DirectoryIndex, DirectoryNode

__all__ = [
    "ArchiveFile",
    "ArchivePlan",
    "ArchiveProgress",
    "ArchiveResult",
    "ArchiverConfig",
    "DEFAULT_EXCLUSIONS",
    "DirectoryIndex",
    "DirectoryNode",
    "ExclusionMatcher",
    "GitIgnoreRule",
    "archive_directories",
    "build_archive_plan",
    "is_ignored",
    "parse_gitignore",
    "scan_directories",
]
