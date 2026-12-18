import type { ChangeStatus, Comparison, ObjectKind, TreeChange } from "@/backend/types";
import { isInternalAppFile } from "@/domains/versions/fileVisibility";
import { CHIP_ORDER, emptyCounts, type Counts } from "./statuses";

/** A path of the repository: a directory (also a file/directory replacement) or a file-like object. */
export interface GNode {
  path: string;
  name: string;
  kind: "dir" | "file";
  parent: string | null;
  depth: number;
  /** Sorted: directories first, then files, natural order, exact path as tie-break. */
  children: string[];
  /** The change that ends at this path (destination of a rename included). */
  change: TreeChange | null;
  objectKind: ObjectKind;
  /** Deleted paths, rename sources and directories made only of such paths. */
  ghost: boolean;
  /** Rename source: where the file went. */
  renameTo: string | null;
  /** A file replaced by a directory, or the reverse. `fileChange` is the file side. */
  replacement: { from: "file" | "dir"; to: "file" | "dir"; fileChange: TreeChange | null } | null;
  /** Per primary status, over this node and its descendants. */
  counts: Counts;
  /** Descendant files that exist in the target (ghosts excluded). */
  files: number;
  /** Descendant paths with any change (ghost rename sources excluded). */
  changed: number;
  additions: number;
  deletions: number;
}

export interface RenamePair { from: string; to: string; similarity: number | null }

export interface Model {
  root: string;
  nodes: Map<string, GNode>;
  renames: RenamePair[];
  /** Every path that carries a change, in tree order. */
  changeOrder: string[];
  /** Change per path, for the list view and the editor. */
  changes: TreeChange[];
  /** Position of every path in tree order (for "next change" from any selection). */
  position: Map<string, number>;
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const parentOf = (path: string) => (path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "");
const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

function blank(path: string, kind: "dir" | "file", parent: string | null, depth: number, objectKind: ObjectKind = "file"): GNode {
  return {
    path, name: nameOf(path), kind, parent, depth, children: [], change: null, objectKind, ghost: false, renameTo: null,
    replacement: null, counts: emptyCounts(), files: 0, changed: 0, additions: 0, deletions: 0,
  };
}

export interface BuildOptions { rootName: string; showIgnored: boolean }

/** Builds the path tree from the target snapshot plus every change (deleted paths and rename sources included). */
export function buildModel(data: Comparison, opts: BuildOptions): Model {
  const nodes = new Map<string, GNode>();
  const root = blank("", "dir", null, 0);
  root.name = opts.rootName;
  nodes.set("", root);

  const ensureDir = (path: string): GNode => {
    const existing = nodes.get(path);
    if (existing) {
      if (existing.kind === "file") convertToDir(existing, existing.ghost ? "file" : "dir");
      return existing;
    }
    const parent = ensureDir(parentOf(path));
    const node = blank(path, "dir", parent.path, parent.depth + 1);
    nodes.set(path, node);
    parent.children.push(path);
    return node;
  };
  /** A file node that gains children: the path is a file on one side and a directory on the other. */
  const convertToDir = (node: GNode, from: "file" | "dir") => {
    const fileChange = node.change;
    node.kind = "dir";
    node.replacement = { from, to: from === "file" ? "dir" : "file", fileChange };
  };

  const putFile = (path: string, objectKind: ObjectKind, change: TreeChange | null, ghost: boolean, renameTo: string | null) => {
    const parent = ensureDir(parentOf(path));
    const existing = nodes.get(path);
    if (existing && existing.kind === "dir") {
      // Directory and file at the same path: it is a replacement.
      existing.replacement = { from: ghost ? "file" : "dir", to: ghost ? "dir" : "file", fileChange: change };
      existing.change = change;
      return;
    }
    if (existing) {
      existing.change = change ?? existing.change;
      existing.ghost = ghost;
      existing.objectKind = objectKind;
      existing.renameTo = renameTo;
      return;
    }
    const node = blank(path, "file", parent.path, parent.depth + 1, objectKind);
    node.change = change;
    node.ghost = ghost;
    node.renameTo = renameTo;
    nodes.set(path, node);
    parent.children.push(path);
  };

  for (const entry of data.snapshot) {
    if (isInternalAppFile(entry.path)) continue;
    putFile(entry.path, entry.kind, null, false, null);
  }

  const changes: TreeChange[] = [];
  const renames: RenamePair[] = [];
  for (const change of data.entries) {
    if (isInternalAppFile(change.path)) continue;
    if (change.status === "ignored" && !opts.showIgnored) continue;
    changes.push(change);
    const kind = change.new_kind ?? change.old_kind ?? "file";
    if (change.status === "deleted") {
      putFile(change.path, kind, change, true, null);
    } else if (change.status === "renamed" && change.old_path) {
      putFile(change.path, kind, change, false, null);
      putFile(change.old_path, change.old_kind ?? kind, null, true, change.path);
      renames.push({ from: change.old_path, to: change.path, similarity: change.similarity });
    } else {
      putFile(change.path, kind, change, false, null);
    }
  }

  // Sorting, aggregation and ghost directories, bottom-up.
  const order: string[] = [];
  const walk = (node: GNode) => {
    node.children.sort((a, b) => {
      const na = nodes.get(a)!, nb = nodes.get(b)!;
      if ((na.kind === "dir") !== (nb.kind === "dir")) return na.kind === "dir" ? -1 : 1;
      return collator.compare(na.name, nb.name) || (a < b ? -1 : a > b ? 1 : 0);
    });
    order.push(node.path);
    let ghosts = 0;
    for (const childPath of node.children) {
      const child = nodes.get(childPath)!;
      walk(child);
      for (const status of Object.keys(node.counts) as ChangeStatus[]) node.counts[status] += child.counts[status];
      node.files += child.files;
      node.changed += child.changed;
      node.additions += child.additions;
      node.deletions += child.deletions;
      if (child.ghost) ghosts += 1;
    }
    const own = node.change;
    if (node.kind === "file") {
      if (own) {
        node.counts[own.status] += 1;
        node.changed += 1;
        node.additions += own.additions ?? 0;
        node.deletions += own.deletions ?? 0;
      }
      if (!node.ghost) node.files += 1;
    } else if (node.replacement?.fileChange) {
      // The file side of a replacement counts once, like any other changed file.
      const c = node.replacement.fileChange;
      node.counts[c.status] += 1;
      node.changed += 1;
      node.additions += c.additions ?? 0;
      node.deletions += c.deletions ?? 0;
    }
    if (node.kind === "dir" && node.path !== "" && node.children.length > 0 && ghosts === node.children.length) node.ghost = true;
  };
  walk(root);

  return { root: "", nodes, renames, position: new Map(order.map((p, i) => [p, i])), changeOrder: order.filter((p) => nodes.get(p)!.change !== null || nodes.get(p)!.replacement?.fileChange), changes };
}

// ---- filters ------------------------------------------------------------------------------

export interface Filters { query: string; onlyChanged: boolean }

const norm = (s: string) => s.toLowerCase();
const isChangedNode = (n: GNode) => n.change !== null || n.renameTo !== null || n.replacement?.fileChange != null;

export interface Visibility {
  /** Paths kept by the filters (ancestors of matches included). */
  included: Set<string>;
  /** Paths that match the search text. */
  matches: Set<string>;
  searching: boolean;
  /** Unchanged items the "only changed" filter hides. */
  hiddenUnchanged: number;
}

/** Applies "only changed" and the search text. A directory stays when something below it stays. */
export function applyFilters(model: Model, filters: Filters): Visibility {
  const q = norm(filters.query.trim());
  const searching = q.length > 0;
  const included = new Set<string>();
  const matches = new Set<string>();
  let hiddenUnchanged = 0;

  const visit = (node: GNode): boolean => {
    let keep = false;
    for (const childPath of node.children) if (visit(model.nodes.get(childPath)!)) keep = true;
    const own = node.path !== "" && (isChangedNode(node) || node.changed > 0);
    const passesChanged = !filters.onlyChanged || own || node.path === "";
    const matched = searching && node.path !== "" && (norm(node.name).includes(q) || norm(node.path).includes(q));
    if (matched) matches.add(node.path);
    const selfKept = passesChanged && (!searching || matched);
    if (filters.onlyChanged && !passesChanged && node.kind === "file") hiddenUnchanged += 1;
    const included_ = node.path === "" || selfKept || keep;
    if (included_) included.add(node.path);
    return included_ && node.path !== "";
  };
  visit(model.nodes.get(model.root)!);
  // With "only changed", a directory that survives only through a child keeps hierarchy but is not "unchanged".
  return { included, matches, searching, hiddenUnchanged };
}

// ---- expansion ----------------------------------------------------------------------------

/** Expanded unless the user said otherwise: the root, and every directory that holds changes. */
export function isExpanded(node: GNode, explicit: Record<string, boolean>, forcedOpen: Set<string>): boolean {
  if (node.kind !== "dir") return false;
  if (forcedOpen.has(node.path)) return true;
  const own = explicit[node.path];
  if (own !== undefined) return own;
  return node.path === "" || node.changed > 0;
}

/** Ancestors of the search matches: opened regardless of earlier choices so results are visible. */
export function forcedOpenFor(model: Model, matches: Set<string>): Set<string> {
  const out = new Set<string>();
  for (const path of matches) {
    let cur = model.nodes.get(path)?.parent;
    while (cur !== null && cur !== undefined && !out.has(cur)) {
      out.add(cur);
      cur = model.nodes.get(cur)?.parent;
    }
  }
  return out;
}

/** Children shown under a node: none when it is collapsed or when the filters drop them. */
export function visibleChildren(node: GNode, vis: Visibility, explicit: Record<string, boolean>, forced: Set<string>): string[] {
  if (node.kind !== "dir" || !isExpanded(node, explicit, forced)) return [];
  return node.children.filter((c) => vis.included.has(c));
}

/** Nearest ancestor (or the node itself) that is on screen, for rename relations hidden by collapse. */
export function visibleRepresentative(model: Model, path: string, shown: Set<string>): string | null {
  let cur: string | null = path;
  while (cur !== null) {
    if (shown.has(cur)) return cur;
    cur = model.nodes.get(cur)?.parent ?? null;
  }
  return null;
}

export function ancestorsOf(model: Model, path: string): string[] {
  const out: string[] = [];
  let cur = model.nodes.get(path)?.parent ?? null;
  while (cur !== null) {
    out.push(cur);
    cur = model.nodes.get(cur)?.parent ?? null;
  }
  return out;
}

/** The changed files below a directory, in tree order. */
export function changedDescendants(model: Model, dir: string): GNode[] {
  const out: GNode[] = [];
  const walk = (n: GNode) => {
    for (const c of n.children) {
      const child = model.nodes.get(c)!;
      if (child.kind === "file" && child.change) out.push(child);
      else if (child.kind === "dir") {
        if (child.replacement?.fileChange) out.push(child);
        walk(child);
      }
    }
  };
  const start = model.nodes.get(dir);
  if (start) walk(start);
  return out;
}

export { CHIP_ORDER };

/** The change after (or before) `selected` in tree order, wrapping around; works from directories too. */
export function stepChange(model: Model, changeOrder: string[], selected: string | null, dir: 1 | -1): string | null {
  if (changeOrder.length === 0) return null;
  const at = selected !== null ? model.position.get(selected) : undefined;
  if (at === undefined) return changeOrder[dir === 1 ? 0 : changeOrder.length - 1]!;
  const pos = (p: string) => model.position.get(p) ?? 0;
  const next = dir === 1 ? changeOrder.find((p) => pos(p) > at) : [...changeOrder].reverse().find((p) => pos(p) < at);
  return next ?? changeOrder[dir === 1 ? 0 : changeOrder.length - 1]!;
}
