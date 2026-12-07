# MosaicPlus Archiver

A reusable, standard-library-only Python TUI for building filtered ZIP archives from a project directory.

## Requirements

- Python 3.10 or newer
- No third-party runtime packages (the optional package-install workflow uses setuptools)

## Run

From this directory:

```bash
python -m archiver --root /path/to/MosaicPlus
```

Or run against the current working directory:

```bash
python -m archiver
```

Optional package installation (creates the `mosaicplus-archiver` command):

```bash
python -m pip install .
mosaicplus-archiver --root /path/to/MosaicPlus
```

Useful options:

```bash
python -m archiver --root /path/to/project --exclude '*.log' --exclude 'cache/**'
python -m archiver --root /path/to/project --ignore-hidden --no-gitignore
```

The TUI also asks for:

- directory IDs to archive (comma-separated; ID `0` means the project root);
- whether hidden files and directories should be ignored;
- whether `.gitignore` rules should be applied;
- additional exclusion patterns;
- output directory and archive filename.

Relative output directories are resolved against the project root. The default output directory is the project root.

## Default exclusions

The default exclusion set is centralized in `archiver/config.py` and can be extended with `--exclude` or through the TUI:

- `.git`
- `__pycache__`
- `.pytest_cache`
- `.mypy_cache`
- `.ruff_cache`
- `node_modules`
- `target`
- `dist`
- `build`

Hidden paths are **not** excluded by default.

## Git ignore behavior

The built-in `.gitignore` matcher supports comments, negation, `*`, `?`, character classes, `**`, directory-only patterns, anchoring, and nested `.gitignore` files. It implements the commonly used Git ignore semantics using only the standard library; it is not intended to claim perfect parity with every edge case in Git's full pattern specification. The matcher is isolated in `archiver/gitignore.py`.

## Tests

Run the test suite from this directory:

```bash
python -m unittest discover -s tests -v
```

## Programmatic API

```python
from pathlib import Path
from archiver import archive_directories

result = archive_directories(
    root=Path('/path/to/project'),
    directories=[Path('/path/to/project/src')],
    destination=Path('/path/to/output/project_src.zip'),
    exclusions={'.git', 'node_modules', 'target'},
    ignore_hidden=False,
    respect_gitignore=True,
)

print(result.files_archived, result.archive_size, result.errors)
```

The archive engine does not depend on the TUI. Progress can be observed through the optional `progress_callback` argument.
