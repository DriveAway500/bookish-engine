"""ZIP planning and generation, independent from the terminal interface."""

from __future__ import annotations

import errno
import os
import stat
import tempfile
import time
import zipfile
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Callable, Iterable

from .exclusions import ExclusionMatcher
from .gitignore import GitIgnoreRule, is_ignored, load_local_gitignore


@dataclass(frozen=True, slots=True)
class ArchiveFile:
    source: Path
    archive_name: str
    size: int


@dataclass(slots=True)
class ArchivePlan:
    files: list[ArchiveFile] = field(default_factory=list)
    empty_directories: list[str] = field(default_factory=list)
    skipped_files: int = 0
    errors: list[str] = field(default_factory=list)

    @property
    def total_size(self) -> int:
        return sum(item.size for item in self.files)


@dataclass(frozen=True, slots=True)
class ArchiveProgress:
    current_file: str
    processed_files: int
    total_files: int
    original_size: int
    total_size: int
    skipped_files: int
    error_count: int

    @property
    def percentage(self) -> float:
        if self.total_files == 0:
            return 100.0
        return min(100.0, self.processed_files * 100.0 / self.total_files)


@dataclass(slots=True)
class ArchiveResult:
    destination: Path
    files_archived: int
    total_files: int
    skipped_files: int
    errors: list[str]
    original_size: int
    archive_size: int

    @property
    def compression_ratio(self) -> float:
        if self.original_size <= 0:
            return 0.0
        return max(0.0, (1.0 - self.archive_size / self.original_size) * 100.0)



def build_archive_plan(
    *,
    root: Path,
    directories: Iterable[Path],
    exclusions: Iterable[str] = (),
    ignore_hidden: bool = False,
    respect_gitignore: bool = True,
    exclude_absolute_paths: Iterable[Path] = (),
) -> ArchivePlan:
    """Collect eligible files and empty directories before writing the ZIP."""

    root = root.expanduser().resolve(strict=True)
    if not root.is_dir():
        raise NotADirectoryError(root)

    selected_relatives: set[PurePosixPath] = set()
    for directory in directories:
        lexical_candidate = Path(os.path.abspath(Path(directory).expanduser()))
        try:
            relative = PurePosixPath(lexical_candidate.relative_to(root).as_posix())
        except ValueError as exc:
            raise ValueError(
                f"Selected directory is outside project root: {lexical_candidate}"
            ) from exc

        # Reject symlinks in every component of the selected path. Resolving
        # first would silently turn a selected symlink into its target.
        current = root
        for part in relative.parts:
            current = current / part
            if current.is_symlink():
                raise ValueError(f"Selected directory path contains a symbolic link: {current}")

        candidate = lexical_candidate.resolve(strict=True)
        if not candidate.is_dir():
            raise NotADirectoryError(candidate)
        selected_relatives.add(relative)

    if not selected_relatives:
        raise ValueError("At least one directory must be selected")

    # Normalize overlapping paths even when the caller did not use DirectoryIndex.
    normalized: set[PurePosixPath] = set()
    for selected in sorted(
        selected_relatives,
        key=lambda value: (len(value.parts), value.as_posix()),
    ):
        if not any(parent == selected or parent in selected.parents for parent in normalized):
            normalized.add(selected)
    selected_relatives = normalized

    matcher = ExclusionMatcher(exclusions, ignore_hidden=ignore_hidden)
    excluded_absolute = {
        Path(path).expanduser().resolve(strict=False)
        for path in exclude_absolute_paths
    }
    plan = ArchivePlan()
    seen_files: set[str] = set()
    seen_directories: set[str] = set()

    def visit(
        directory: Path,
        relative_directory: PurePosixPath,
        inherited_rules: list[GitIgnoreRule],
        include_all: bool,
    ) -> bool:
        """Return True when this subtree contributes any archive entry."""

        rules = (
            load_local_gitignore(
                directory,
                relative_directory,
                inherited_rules,
                warnings=plan.errors,
            )
            if respect_gitignore
            else list(inherited_rules)
        )
        try:
            with os.scandir(directory) as iterator:
                entries = sorted(iterator, key=lambda entry: (entry.name.casefold(), entry.name))
        except OSError as exc:
            plan.errors.append(f"Cannot read directory {directory}: {exc}")
            return False

        contributed = False
        for entry in entries:
            path = Path(entry.path)
            relative = PurePosixPath(path.relative_to(root).as_posix())

            try:
                if entry.is_symlink():
                    # Symlinks are intentionally not followed or archived.
                    if include_all and not entry.is_dir(follow_symlinks=False):
                        plan.skipped_files += 1
                    continue

                is_directory = entry.is_dir(follow_symlinks=False)
                is_file = entry.is_file(follow_symlinks=False)
            except OSError as exc:
                plan.errors.append(f"Cannot inspect {path}: {exc}")
                continue

            if matcher.is_excluded(relative, is_dir=is_directory):
                if include_all and is_file:
                    plan.skipped_files += 1
                continue
            if respect_gitignore and is_ignored(relative, is_dir=is_directory, rules=rules):
                if include_all and is_file:
                    plan.skipped_files += 1
                continue

            if is_directory:
                # Avoid selecting or traversing outside the set of requested
                # directories. Ancestors are traversed only to reach selections.
                is_selected = relative in selected_relatives
                is_ancestor = any(
                    selected != relative and relative in selected.parents
                    for selected in selected_relatives
                )
                if not (include_all or is_selected or is_ancestor):
                    continue

                child_contributed = visit(
                    path,
                    relative,
                    rules,
                    include_all or is_selected,
                )
                if child_contributed:
                    contributed = True
                elif include_all or is_selected:
                    directory_name = relative.as_posix().rstrip("/") + "/"
                    if directory_name not in seen_directories:
                        plan.empty_directories.append(directory_name)
                        seen_directories.add(directory_name)
                    contributed = True
                continue

            if is_file and include_all:
                resolved = path.resolve(strict=False)
                if resolved in excluded_absolute:
                    continue
                try:
                    stat_result = entry.stat(follow_symlinks=False)
                except OSError as exc:
                    plan.errors.append(f"Cannot stat file {path}: {exc}")
                    plan.skipped_files += 1
                    continue

                archive_name = relative.as_posix()
                if archive_name in seen_files:
                    continue
                seen_files.add(archive_name)
                plan.files.append(
                    ArchiveFile(source=path, archive_name=archive_name, size=stat_result.st_size)
                )
                contributed = True
            elif include_all and not is_directory and not is_file:
                # Sockets, device nodes, FIFOs, and other special files are
                # deliberately excluded.
                plan.skipped_files += 1

        return contributed

    # Traverse from the project root so root and nested .gitignore files are
    # applied in the same way regardless of which subdirectory was selected.
    root_selected = PurePosixPath(".") in selected_relatives
    visit(root, PurePosixPath("."), [], root_selected)

    # A selected nested directory may disappear between tree scan and planning.
    # Detect it even if traversal could not reach it.
    for selected in selected_relatives:
        if selected == PurePosixPath("."):
            continue
        selected_path = root.joinpath(*selected.parts)
        if not selected_path.is_dir():
            plan.errors.append(f"Selected directory no longer exists: {selected_path}")

    return plan


def _zip_info_from_stat(archive_name: str, source_stat: os.stat_result) -> zipfile.ZipInfo:
    """Build member metadata from the already-open file descriptor."""

    try:
        date_time = time.localtime(source_stat.st_mtime)[:6]
    except (OverflowError, OSError, ValueError):
        date_time = (1980, 1, 1, 0, 0, 0)
    if date_time[0] < 1980:
        date_time = (1980, 1, 1, 0, 0, 0)
    elif date_time[0] > 2107:
        date_time = (2107, 12, 31, 23, 59, 58)

    info = zipfile.ZipInfo(archive_name, date_time=date_time)
    info.create_system = 3
    info.external_attr = (stat.S_IFREG | stat.S_IMODE(source_stat.st_mode)) << 16
    info.file_size = source_stat.st_size
    return info


def archive_directories(
    *,
    root: Path,
    directories: Iterable[Path],
    destination: Path,
    exclusions: Iterable[str] = (),
    ignore_hidden: bool = False,
    respect_gitignore: bool = True,
    compression_level: int = 6,
    overwrite: bool = False,
    progress_callback: Callable[[ArchiveProgress], None] | None = None,
) -> ArchiveResult:
    """Create a ZIP archive atomically and return a detailed report.

    ``destination`` is the complete output filename, not merely a directory.
    The temporary archive is created alongside it and renamed into place only
    after the ZIP central directory has been written successfully.
    """

    if not 0 <= compression_level <= 9:
        raise ValueError("compression_level must be between 0 and 9")

    root = root.expanduser().resolve(strict=True)
    destination = destination.expanduser().resolve(strict=False)
    if destination.suffix.lower() != ".zip":
        raise ValueError("Archive destination must have a .zip extension")

    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists() and not overwrite:
        raise FileExistsError(destination)

    plan = build_archive_plan(
        root=root,
        directories=directories,
        exclusions=exclusions,
        ignore_hidden=ignore_hidden,
        respect_gitignore=respect_gitignore,
        exclude_absolute_paths=[destination],
    )
    errors = list(plan.errors)
    skipped_files = plan.skipped_files
    processed_files = 0
    files_archived = 0
    original_size = 0
    temporary_path: Path | None = None

    try:
        descriptor, temporary_name = tempfile.mkstemp(
            prefix=f".{destination.name}.",
            suffix=".tmp",
            dir=destination.parent,
        )
        os.close(descriptor)
        temporary_path = Path(temporary_name)

        with zipfile.ZipFile(
            temporary_path,
            mode="w",
            compression=zipfile.ZIP_DEFLATED,
            compresslevel=compression_level,
            allowZip64=True,
        ) as archive:
            for item in plan.files:
                if progress_callback is not None:
                    progress_callback(
                        ArchiveProgress(
                            current_file=item.archive_name,
                            processed_files=processed_files,
                            total_files=len(plan.files),
                            original_size=original_size,
                            total_size=plan.total_size,
                            skipped_files=skipped_files,
                            error_count=len(errors),
                        )
                    )

                processed_files += 1
                descriptor: int | None = None
                try:
                    # lstat also protects platforms without O_NOFOLLOW. On
                    # platforms that provide it, the open flag closes the
                    # remaining symlink race for the final path component.
                    path_stat = item.source.lstat()
                    if not stat.S_ISREG(path_stat.st_mode):
                        skipped_files += 1
                        errors.append(f"Skipped non-regular or symbolic-link file: {item.source}")
                    else:
                        flags = os.O_RDONLY | getattr(os, "O_BINARY", 0)
                        flags |= getattr(os, "O_NOFOLLOW", 0)
                        descriptor = os.open(item.source, flags)
                except OSError as exc:
                    skipped_files += 1
                    errors.append(f"Cannot open {item.source}: {exc}")

                if descriptor is not None:
                    source_stream = os.fdopen(descriptor, "rb")
                    with source_stream:
                        source_stat = os.fstat(source_stream.fileno())
                        if not stat.S_ISREG(source_stat.st_mode):
                            skipped_files += 1
                            errors.append(f"Skipped non-regular file: {item.source}")
                        else:
                            info = _zip_info_from_stat(item.archive_name, source_stat)
                            info.compress_type = zipfile.ZIP_DEFLATED
                            info._compresslevel = compression_level
                            # A failure after opening the ZIP member aborts the
                            # complete temporary archive. Continuing could
                            # commit a truncated member with an invalid CRC.
                            with archive.open(info, mode="w") as output_stream:
                                copied_size = 0
                                while True:
                                    chunk = source_stream.read(1024 * 1024)
                                    if not chunk:
                                        break
                                    output_stream.write(chunk)
                                    copied_size += len(chunk)
                            files_archived += 1
                            original_size += copied_size

                if progress_callback is not None:
                    progress_callback(
                        ArchiveProgress(
                            current_file=item.archive_name,
                            processed_files=processed_files,
                            total_files=len(plan.files),
                            original_size=original_size,
                            total_size=plan.total_size,
                            skipped_files=skipped_files,
                            error_count=len(errors),
                        )
                    )

            archive_names = {item.archive_name for item in plan.files}
            for directory_name in plan.empty_directories:
                if directory_name not in archive_names:
                    info = zipfile.ZipInfo(directory_name)
                    info.create_system = 3
                    info.external_attr = (0o40775 << 16) | 0x10
                    archive.writestr(info, b"")

        if progress_callback is not None:
            progress_callback(
                ArchiveProgress(
                    current_file="",
                    processed_files=processed_files,
                    total_files=len(plan.files),
                    original_size=original_size,
                    total_size=plan.total_size,
                    skipped_files=skipped_files,
                    error_count=len(errors),
                )
            )

        # Recheck before committing. For overwrite=False, a hard link provides
        # an atomic no-clobber operation on the same filesystem.
        if overwrite:
            os.replace(temporary_path, destination)
        else:
            os.link(temporary_path, destination)
            temporary_path.unlink()
        temporary_path = None

    except BaseException:
        if temporary_path is not None:
            try:
                temporary_path.unlink(missing_ok=True)
            except OSError:
                pass
        raise

    try:
        archive_size = destination.stat().st_size
    except OSError as exc:
        errors.append(f"Cannot determine final archive size: {exc}")
        archive_size = 0

    return ArchiveResult(
        destination=destination,
        files_archived=files_archived,
        total_files=len(plan.files),
        skipped_files=skipped_files,
        errors=errors,
        original_size=original_size,
        archive_size=archive_size,
    )
