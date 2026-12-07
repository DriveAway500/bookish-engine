"""Built-in generation profiles and corruption scenarios."""

from dataclasses import dataclass, asdict
from typing import Any


@dataclass(frozen=True)
class Profile:
    description: str
    folders: int
    depth: int
    documents_per_folder: int
    document_bytes: int
    shape: str = "balanced"
    graph_shape: str = "chain"
    connections: int | None = None
    template: str | None = None
    corruptions: tuple[str, ...] = ()

    def as_dict(self) -> dict[str, Any]:
        return asdict(self)


DEFAULT_CORRUPTIONS = (
    "malformed-json",
    "unsupported-version",
    "missing-view-state",
    "wrong-field-type",
    "non-finite-number",
    "zero-size",
    "invalid-zoom",
    "duplicate-connection-id",
    "dangling-reference",
    "oversized-id",
    "invalid-relative-path",
    "absolute-path",
    "long-label",
    "oversized-metadata",
)

CORRUPTION_DESCRIPTIONS = {
    "malformed-json": "Truncated or syntactically invalid canvas JSON.",
    "unsupported-version": "A canvas schema version other than 1.",
    "missing-view-state": "The required viewState object is absent.",
    "wrong-field-type": "A canvas field uses an incompatible JSON type.",
    "non-finite-number": "A coordinate contains NaN, which JSON serializers may reject.",
    "zero-size": "A piece has a zero width.",
    "invalid-zoom": "The view zoom is zero.",
    "duplicate-connection-id": "Two connections share the same numeric ID.",
    "dangling-reference": "A connection refers to a piece that does not exist.",
    "oversized-id": "A connection ID reaches the JavaScript-safe-integer boundary.",
    "invalid-relative-path": "A piece key attempts to traverse above its canvas folder.",
    "absolute-path": "A piece key is an absolute path.",
    "long-label": "A connection label is intentionally very large.",
    "oversized-metadata": "A canvas JSON file exceeds the 5 MiB load limit.",
}

BOOK_CORRUPTIONS = {
    "invalid-json": "Write malformed JSON to the frontend-interpreted book.json.",
    "invalid-version": "Use an unsupported book schema version.",
    "wrong-field-types": "Use invalid types for Zod-validated book settings.",
    "legacy-v1": "Write a version 1 book.json with a legacy readingOrder field.",
}

PROFILES: dict[str, Profile] = {
    "standard": Profile(
        "A compact, realistic project with nested folders, Markdown files, and valid canvases.",
        folders=12, depth=3, documents_per_folder=3, document_bytes=2048,
    ),
    "large-book": Profile(
        "A multi-folder manuscript with many medium-sized Markdown documents.",
        folders=40, depth=4, documents_per_folder=12, document_bytes=16384,
    ),
    "deep-nesting": Profile(
        "A long directory chain designed to exercise recursive tree handling.",
        folders=100, depth=100, documents_per_folder=1, document_bytes=512,
        shape="deep",
    ),
    "wide-tree": Profile(
        "A broad project with many sibling folders and a large root canvas.",
        folders=1000, depth=1, documents_per_folder=1, document_bytes=256,
        shape="wide",
    ),
    "graph-heavy": Profile(
        "A project with large canvases and dense, valid connection sets.",
        folders=2, depth=1, documents_per_folder=250, document_bytes=128,
        graph_shape="random", connections=2500,
    ),
    "document-heavy": Profile(
        "A project containing many sizeable Markdown documents.",
        folders=10, depth=2, documents_per_folder=40, document_bytes=131072,
    ),
    "metadata-corruption": Profile(
        "A valid base project plus isolated canvas fixtures for each corruption scenario.",
        folders=0, depth=1, documents_per_folder=4, document_bytes=128,
        corruptions=DEFAULT_CORRUPTIONS,
    ),
    "everything": Profile(
        "A combined moderate stress corpus with hierarchy, documents, graphs, and corrupt fixtures.",
        folders=30, depth=8, documents_per_folder=8, document_bytes=8192,
        graph_shape="random", connections=80, corruptions=DEFAULT_CORRUPTIONS,
    ),
    "dogfooding": Profile(
        "The supplied NBlueprint dogfooding metadata, with referenced author files materialized.",
        folders=0, depth=1, documents_per_folder=0, document_bytes=0,
        template="dogfooding",
    ),
    "expanded": Profile(
        "The supplied expanded metadata test project, with referenced author files materialized.",
        folders=0, depth=1, documents_per_folder=0, document_bytes=0,
        template="expanded",
    ),
}


def profile_names() -> list[str]:
    return sorted(PROFILES)
