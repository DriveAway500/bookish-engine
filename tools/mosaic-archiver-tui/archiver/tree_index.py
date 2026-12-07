"""Directory tree representation and numeric selection handling."""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath


@dataclass(slots=True)
class DirectoryNode:
    identifier: int
    name: str
    path: Path
    relative_path: PurePosixPath
    children: list["DirectoryNode"] = field(default_factory=list)


class DirectoryIndex:
    """Preorder directory index. IDs remain fixed for this scan session."""

    def __init__(self, root: Path) -> None:
        root = root.resolve()
        self.root = root
        self.root_node = DirectoryNode(
            identifier=0,
            name=root.name or str(root),
            path=root,
            relative_path=PurePosixPath("."),
        )
        self._by_id: dict[int, DirectoryNode] = {0: self.root_node}
        self._next_id = 1

    def add_directory(self, parent: DirectoryNode, path: Path) -> DirectoryNode:
        relative = PurePosixPath(path.relative_to(self.root).as_posix())
        node = DirectoryNode(
            identifier=self._next_id,
            name=path.name,
            path=path,
            relative_path=relative,
        )
        self._next_id += 1
        parent.children.append(node)
        self._by_id[node.identifier] = node
        return node

    def get(self, identifier: int) -> DirectoryNode:
        try:
            return self._by_id[identifier]
        except KeyError as exc:
            raise ValueError(f"Unknown directory ID: {identifier}") from exc

    def __len__(self) -> int:
        return len(self._by_id)

    def render(self) -> str:
        lines = [f"[0] {self.root_node.name}/"]

        def render_children(parent: DirectoryNode, prefix: str) -> None:
            for index, child in enumerate(parent.children):
                last = index == len(parent.children) - 1
                branch = "└── " if last else "├── "
                lines.append(f"{prefix}{branch}[{child.identifier}] {child.name}/")
                render_children(child, prefix + ("    " if last else "│   "))

        render_children(self.root_node, "")
        return "\n".join(lines)

    def parse_selection(self, value: str) -> list[DirectoryNode]:
        """Parse comma-separated IDs and remove duplicate/overlapping paths."""

        tokens = [token.strip() for token in value.split(",") if token.strip()]
        if not tokens:
            raise ValueError("Selection cannot be empty")

        identifiers: list[int] = []
        for token in tokens:
            try:
                identifier = int(token, 10)
            except ValueError as exc:
                raise ValueError(f"Invalid directory ID: {token!r}") from exc
            if identifier < 0:
                raise ValueError(f"Directory IDs cannot be negative: {identifier}")
            if identifier not in self._by_id:
                raise ValueError(f"Unknown directory ID: {identifier}")
            if identifier not in identifiers:
                identifiers.append(identifier)

        # Root selection makes every other selection redundant.
        if 0 in identifiers:
            return [self.root_node]

        selected = [self._by_id[identifier] for identifier in identifiers]
        normalized: list[DirectoryNode] = []
        for node in selected:
            # Keep the user's selection order while removing a node whenever
            # another selected node is its ancestor (even if selected later).
            has_selected_ancestor = any(
                other.relative_path == node.relative_path
                or other.relative_path in node.relative_path.parents
                for other in selected
                if other is not node
            )
            if not has_selected_ancestor:
                normalized.append(node)
        return normalized
