/** Types mirrored from the Rust IPC DTOs and serializable domain models. */

export type ProjectPath = string;

export type EntryKind = "File" | "Dir";

export interface DirEntryDto {
  path: ProjectPath;
  kind: EntryKind;
  size: number;
  /** Unix timestamp in milliseconds. */
  modified_ms: number;
}

export interface DirtySummary {
  pending_writes: number;
  in_flight: number;
}

export interface ProjectInfo {
  path: string;
  name: string;
  branch: string | null;
  tree: DirEntryDto[];
  dirty: DirtySummary;
}

export interface PieceLayout {
  x: number;
  y: number;
  w: number;
  h: number;
  collapsed: boolean;
  /**
   * Excluded from every generated document (preview, reading order, export).
   * Absent in files written before the flag existed; treat as `false`.
   */
  ignored?: boolean;
}

export interface Connection {
  id: number;
  from: ProjectPath;
  to: ProjectPath;
  label: string;
}

export interface ViewState {
  pan_x: number;
  pan_y: number;
  zoom: number;
}

export interface CanvasMeta {
  folder: ProjectPath;
  schema_version: number;
  /** File and non-empty directory nodes, keyed by project-relative path. */
  pieces: Record<ProjectPath, PieceLayout>;
  connections: Connection[];
  view_state: ViewState;
}

export type CommitIdValue = string;

export interface Author {
  name: string;
  email: string;
}

export interface CommitInfo {
  id: CommitIdValue;
  short_id: string;
  message: string;
  author: Author;
  /** Unix timestamp in seconds. */
  timestamp: number;
  /** Parent commits: empty for the root commit, two for a merge. */
  parents: CommitIdValue[];
}

export interface GitStatus {
  branch: string | null;
  /** Remote-tracking branch such as "origin/main"; null if never pushed / no remote. */
  upstream: string | null;
  /** Local commits not on the remote (0 without a remote). */
  ahead: number;
  /** Remote commits not merged locally, as of the last fetch/pull. */
  behind: number;
  modified: ProjectPath[];
  added: ProjectPath[];
  deleted: ProjectPath[];
  untracked: ProjectPath[];
}

export interface GitRemote {
  name: string;
  url: string;
  contains_credentials: boolean;
}

export interface GitRemoteConfig {
  remotes: GitRemote[];
  explicit_default: string | null;
  effective_default: string | null;
  default_is_valid: boolean;
}

export interface PieceMove {
  path: ProjectPath;
  from: [number, number];
  to: [number, number];
}

export interface CanvasDiff {
  added_pieces: ProjectPath[];
  removed_pieces: ProjectPath[];
  moved: PieceMove[];
  connections_added: Connection[];
  connections_removed: Connection[];
}

export interface FileDiff {
  path: ProjectPath;
  textual: string;
  canvas: CanvasDiff | null;
}

export interface DiffResult {
  files: FileDiff[];
}

export interface BlameLine {
  line_number: number;
  commit: CommitIdValue;
  author: Author;
  timestamp: number;
  content: string;
}

export interface LineRange {
  start: number;
  end: number;
}

export interface PushReport {
  updated: boolean;
  commits_pushed: number;
}

export interface PullReport {
  updated: boolean;
  commits_pulled: number;
  conflicts: ProjectPath[];
}

export type ExportSource =
  | { type: "folder"; folder: ProjectPath }
  | { type: "explicit_order"; paths: ProjectPath[] };

export type ExportOrdering = "connections" | "spatial" | "alphabetical" | "reading_flow";

export interface ExportOptions {
  source: ExportSource;
  /** Folder sources only. Defaults to "connections" (arrows mean "next"). */
  ordering?: ExportOrdering;
  include_toc?: boolean;
  number_chapters?: boolean;
  /** Absolute output path on the machine running the desktop application. */
  output: string;
}

export type ExportWarning =
  | { kind: "missing_document"; path: ProjectPath }
  | { kind: "empty_canvas"; path: ProjectPath }
  | { kind: "skipped_non_markdown"; path: ProjectPath }
  | { kind: "cycle_broken"; path: ProjectPath }
  | { kind: "branch"; path: ProjectPath; targets: ProjectPath[] }
  | { kind: "merge"; path: ProjectPath; sources: ProjectPath[] }
  | { kind: "disconnected_components"; roots: ProjectPath[] }
  | { kind: "missing_image"; path: ProjectPath }
  | { kind: "unresolved_image"; path: ProjectPath; reference: string }
  | { kind: "asset_overwritten"; file_name: string }
  | { kind: "image_not_embedded"; path: ProjectPath };

export type EdgeResolutionStatus = "respected" | "overridden";

export interface EdgeResolution {
  connection_id: number;
  status: EdgeResolutionStatus;
  reason: string | null;
}

export interface ReadingOrderReport {
  paths: ProjectPath[];
  warnings: ExportWarning[];
  edge_resolutions: EdgeResolution[];
}

export interface ExportReport {
  /** Markdown documents written. */
  documents: number;
  /** Image files written next to the Markdown output. */
  assets: number;
  total_bytes: number;
  warnings: ExportWarning[];
}

export type ImportKind = "image" | "markdown" | "asset";

export interface ImportedFile {
  source: string;
  path: ProjectPath;
  kind: ImportKind;
}

export interface ImportSkip {
  source: string;
  reason: string;
}

export interface UnresolvedReference {
  document: ProjectPath;
  reference: string;
}

export interface ImportReport {
  imported: ImportedFile[];
  skipped: ImportSkip[];
  unresolved: UnresolvedReference[];
  rewritten_references: number;
}

export interface ReconcileReport {
  scanned: number;
  drift_resolved: number;
  conflicts: number;
}

export type ConflictKind = "DirtyVsExternal" | "DeletedExternally";
export type ExternalKind = "Modified" | "Created" | "Removed";

export interface FileSavedEvent {
  type: "file_saved";
  path: ProjectPath;
}

export interface ExternalChangeEvent {
  type: "external_change";
  path: ProjectPath;
  kind: ExternalKind;
}

export interface FileConflictEvent {
  type: "conflict";
  path: ProjectPath;
  kind: ConflictKind;
}

export type SaveFailureKind =
  | "write_failed"
  | "drift_detected"
  | "operation_failed"
  | "cancelled";

export interface FileSaveFailedEvent {
  type: "save_failed";
  path: ProjectPath | null;
  kind: SaveFailureKind;
  message: string;
}

export interface DirtyChangedEvent {
  type: "dirty_changed";
  count: number;
}

export interface UncommittedChangedEvent {
  type: "uncommitted_changed";
  count: number;
}

export interface TreeChangedEvent {
  type: "tree_changed";
}

export type DomainEvent =
  | FileSavedEvent
  | FileSaveFailedEvent
  | ExternalChangeEvent
  | FileConflictEvent
  | DirtyChangedEvent
  | UncommittedChangedEvent
  | TreeChangedEvent;

export interface BackendEventMap {
  "file:saved": FileSavedEvent;
  "file:save-failed": FileSaveFailedEvent;
  "file:external-change": ExternalChangeEvent;
  "file:conflict": FileConflictEvent;
  "project:dirty-changed": DirtyChangedEvent;
  "project:uncommitted-changed": UncommittedChangedEvent;
  "project:tree-changed": TreeChangedEvent;
  /** The event queue overflowed: reload tree, dirty summary and open files. */
  "project:resync": null;
}

export type BackendEventName = keyof BackendEventMap;
export type BackendEventHandler<K extends BackendEventName> = (
  payload: BackendEventMap[K],
) => void;

export type MosaicErrorCode =
  | "IO"
  | "INVALID_PATH"
  | "INVALID_METADATA"
  | "GIT"
  | "CONFLICT"
  | "NOT_A_PROJECT"
  | "AUTH_REQUIRED"
  | "EXPORT"
  | "NOT_FOUND"
  | "ALREADY_EXISTS"
  | "UNSUPPORTED"
  | "NO_PROJECT_OPEN"
  | "INTERNAL";

export interface MosaicErrorPayload {
  code: MosaicErrorCode;
  message: string;
  details: Record<string, unknown> | null;
}

/** Result of `file_snapshot`: content plus sync flags. */
export interface FileDto {
  path: ProjectPath;
  content: string;
  on_disk_hash: string | null;
  dirty: boolean;
  conflicted: boolean;
  read_only: boolean;
}

export type ConflictResolution = "keep_mine" | "take_theirs";

export interface RecentProject {
  path: string;
  name: string;
  /** Unix timestamp in milliseconds. */
  last_opened_ms: number;
  /** False when the folder no longer exists. */
  exists: boolean;
}
