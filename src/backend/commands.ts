import { invokeBackend } from "./invoke";
import type {
  Author,
  BlameLine,
  CanvasMeta,
  CommitInfo,
  CommitIdValue,
  CompareRequest,
  Comparison,
  DiffResult,
  DirEntryDto,
  DirtySummary,
  ExportOptions,
  ExportReport,
  FileComparison,
  GitRefs,
  GitStatus,
  GitRemoteConfig,
  LineRange,
  ConflictResolution,
  FileDto,
  ImportReport,
  ProjectInfo,
  ProjectPath,
  RecentProject,
  ReadingOrderReport,
  ResolvedRef,
  PullReport,
  PushReport,
} from "./types";

/** Project lifecycle and persistence controls. */
export const projectApi = {
  open(path: string): Promise<ProjectInfo> {
    return invokeBackend("project_open", { path });
  },

  create(path: string): Promise<ProjectInfo> {
    return invokeBackend("project_create", { path });
  },

  /** Without `force`, a failing flush keeps the project open and rejects. */
  close(force = false): Promise<void> {
    return invokeBackend("project_close", { force });
  },

  flush(): Promise<void> {
    return invokeBackend("project_flush");
  },

  dirtySummary(): Promise<DirtySummary> {
    return invokeBackend("project_dirty_summary");
  },

  /** Forces a full comparison with the disk (normally automatic). */
  reconcile(): Promise<{ scanned: number; drift_resolved: number; conflicts: number }> {
    return invokeBackend("project_reconcile");
  },

  recentList(): Promise<RecentProject[]> {
    return invokeBackend("project_recent_list");
  },

  recentRemove(path: string): Promise<void> {
    return invokeBackend("project_recent_remove", { path });
  },
};

/** File operations backed by the in-memory project store. */
export const fileApi = {
  read(path: ProjectPath): Promise<string> {
    return invokeBackend("file_read", { path });
  },

  write(path: ProjectPath, content: string): Promise<void> {
    return invokeBackend("file_write", { path, content });
  },

  create(path: ProjectPath): Promise<void> {
    return invokeBackend("file_create", { path });
  },

  rename(from: ProjectPath, to: ProjectPath): Promise<void> {
    return invokeBackend("file_rename", { from, to });
  },

  delete(path: ProjectPath): Promise<void> {
    return invokeBackend("file_delete", { path });
  },

  list(directory = ""): Promise<DirEntryDto[]> {
    return invokeBackend("file_list", { dir: directory });
  },

  tree(): Promise<DirEntryDto[]> {
    return invokeBackend("project_tree");
  },

  /** Content plus dirty/conflicted/read-only flags. */
  snapshot(path: ProjectPath): Promise<FileDto> {
    return invokeBackend("file_snapshot", { path });
  },

  createDir(path: ProjectPath): Promise<void> {
    return invokeBackend("dir_create", { path });
  },

  resolveConflict(path: ProjectPath, resolution: ConflictResolution): Promise<void> {
    return invokeBackend("file_resolve_conflict", { path, resolution });
  },
};

/** Canvas metadata operations. */
export const canvasApi = {
  load(folder: ProjectPath): Promise<CanvasMeta> {
    return invokeBackend("canvas_load", { folder });
  },

  readingOrder(folder: ProjectPath): Promise<ReadingOrderReport> {
    return invokeBackend("canvas_reading_order", { folder });
  },

  save(folder: ProjectPath, meta: CanvasMeta): Promise<void> {
    return invokeBackend("canvas_save", { folder, meta });
  },

  /** Creates the folder if needed plus an empty canvas. */
  create(folder: ProjectPath): Promise<CanvasMeta> {
    return invokeBackend("canvas_create", { folder });
  },
};

/** Git history and remote operations. */
export const gitApi = {
  status(): Promise<GitStatus> {
    return invokeBackend("git_status");
  },

  remoteConfig(): Promise<GitRemoteConfig> {
    return invokeBackend("git_remote_config");
  },

  addRemote(name: string, url: string): Promise<void> {
    return invokeBackend("git_remote_add", { name, url });
  },

  setRemoteUrl(name: string, url: string): Promise<void> {
    return invokeBackend("git_remote_set_url", { name, url });
  },

  removeRemote(name: string): Promise<void> {
    return invokeBackend("git_remote_remove", { name });
  },

  setDefaultRemote(name: string): Promise<void> {
    return invokeBackend("git_remote_set_default", { name });
  },

  commit(message: string, author: Author): Promise<CommitInfo> {
    return invokeBackend("git_commit", {
      message,
      authorName: author.name,
      authorEmail: author.email,
    });
  },

  log(limit = 50, offset = 0): Promise<CommitInfo[]> {
    return invokeBackend("git_log", { limit, offset });
  },

  diff(from: CommitIdValue, to: CommitIdValue): Promise<DiffResult> {
    return invokeBackend("git_diff", { from, to });
  },

  /** Branches, tags and the state of HEAD. */
  refs(): Promise<GitRefs> {
    return invokeBackend("git_refs");
  },

  /** Validates one reference (a revision or a REF_* token). Rejects when it does not exist. */
  resolveRef(spec: string): Promise<ResolvedRef> {
    return invokeBackend("git_resolve_ref", { spec });
  },

  /** Every change between two snapshots: commits, the empty tree, the index or the working tree. */
  compare(request: CompareRequest): Promise<Comparison> {
    return invokeBackend("git_compare", { request });
  },

  /** One file of a comparison, with its patch text. */
  compareFile(request: CompareRequest, path: ProjectPath): Promise<FileComparison> {
    return invokeBackend("git_compare_file", { request, path });
  },

  fileHistory(path: ProjectPath): Promise<CommitInfo[]> {
    return invokeBackend("git_file_history", { path });
  },

  blame(path: ProjectPath, range?: LineRange): Promise<BlameLine[]> {
    return invokeBackend("git_blame", {
      path,
      start: range?.start ?? null,
      end: range?.end ?? null,
    });
  },

  /** Content of `path` as stored in `commit` (read-only; no checkout). */
  fileAt(commit: CommitIdValue, path: ProjectPath): Promise<string> {
    return invokeBackend("git_file_at", { commit, path });
  },

  checkoutParallel(commit: CommitIdValue): Promise<string> {
    return invokeBackend("git_checkout_parallel", { commit });
  },

  restore(commit: CommitIdValue): Promise<void> {
    return invokeBackend("git_restore", { commit });
  },

  clone(url: string, destination: string): Promise<void> {
    return invokeBackend("git_clone", { url, dest: destination });
  },

  push(): Promise<PushReport> {
    return invokeBackend("git_push");
  },

  pull(): Promise<PullReport> {
    return invokeBackend("git_pull");
  },
};

/** Read-only export commands. Output is an absolute filesystem path. */
export const exportApi = {
  markdown(options: ExportOptions): Promise<ExportReport> {
    return invokeBackend("export_markdown", { opts: options });
  },

  docx(options: ExportOptions): Promise<ExportReport> {
    return invokeBackend("export_docx", { opts: options });
  },
};

/** Importing external files and reading project images. */
export const assetApi = {
  /** Copies image files (absolute paths) into the project folder. */
  importImages(folder: ProjectPath, sources: string[]): Promise<ImportReport> {
    return invokeBackend("import_images", { folder, sources });
  },

  /** Copies Markdown files (and the local images they use) into the folder. */
  importMarkdown(folder: ProjectPath, sources: string[]): Promise<ImportReport> {
    return invokeBackend("import_markdown", { folder, sources });
  },

  /** Raw bytes of a project image as the preview shows it (GIF → static PNG). */
  read(path: ProjectPath): Promise<ArrayBuffer> {
    return invokeBackend("asset_read", { path });
  },
};

/** Namespaced API surface intended to be imported by React components/hooks. */
export const backend = {
  project: projectApi,
  files: fileApi,
  canvas: canvasApi,
  git: gitApi,
  export: exportApi,
  assets: assetApi,
} as const;
