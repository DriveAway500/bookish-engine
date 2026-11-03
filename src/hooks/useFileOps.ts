import { useCallback } from "react";
import { toast } from "sonner";
import { useEditorStore, useNoticesStore, useProjectStore, useStructureStore, useUiConfigStore, useVersionsStore } from "@/state";
import { basename, dirname, join, uniqueName } from "@/lib/paths";
import { openExternal, revealInFileManager } from "@/platform/opener";
import { useOpenFile } from "./useOpenFile";
import { useSelectFolder } from "./useSelectFolder";

/** File-system level operations with the editor/canvas bookkeeping they imply. */
export function useFileOps() {
  const openFile = useOpenFile();
  const selectFolder = useSelectFolder();
  const report = (e: unknown, ctx: string) => useNoticesStore.getState().report(e, ctx);
  const existing = () => new Set(useProjectStore.getState().tree.map((e) => e.path));

  const newFile = useCallback(async (folder: string, name?: string) => {
    const path = name ? join(folder, name.endsWith(".md") ? name : `${name}.md`) : uniqueName(folder, "untitled", ".md", existing());
    try { await useProjectStore.getState().createFile(path); await openFile(path); return path; } catch (e) { report(e, "new-file"); return null; }
  }, [openFile]);

  const newFolder = useCallback(async (parent: string, name: string) => {
    try { await useProjectStore.getState().createFolder(join(parent, name)); } catch (e) { report(e, "new-folder"); }
  }, []);

  const rename = useCallback(async (from: string, newName: string) => {
    const to = join(dirname(from), newName);
    if (to === from) return;
    try {
      const ed = useEditorStore.getState();
      const wasOpen = ed.tabs.some((t) => t.kind === "current" && t.path === from);
      await ed.closeByPath(from);
      await useProjectStore.getState().renamePath(from, to);
      if (wasOpen) await openFile(to);
    } catch (e) { report(e, "rename"); }
  }, [openFile]);

  /** Move/rename to an arbitrary project-relative path. */
  const move = useCallback(async (from: string, to: string) => {
    if (to === from || !to.trim()) return;
    try {
      const ed = useEditorStore.getState();
      const wasOpen = ed.tabs.some((t) => t.kind === "current" && t.path === from);
      await ed.closeByPath(from);
      await useProjectStore.getState().renamePath(from, to.replace(/^\/+/, ""));
      if (wasOpen) await openFile(to);
    } catch (e) { report(e, "move"); }
  }, [openFile]);

  const remove = useCallback(async (path: string) => {
    try {
      await useEditorStore.getState().closeByPath(path);
      const s = useStructureStore.getState();
      if (s.canvas?.pieces[path]) s.removePiece(path);
      await useProjectStore.getState().deletePath(path);
      toast.success(`Deleted ${basename(path)}`);
    } catch (e) { report(e, "delete"); }
  }, []);

  const openInExternalEditor = useCallback(async (path: string) => {
    const root = useProjectStore.getState().info?.path;
    if (root) await openExternal(root, path).catch((e) => report(e, "external"));
  }, []);
  const revealOnDisk = useCallback(async (path = "") => {
    const root = useProjectStore.getState().info?.path;
    if (root) await revealInFileManager(root, path).catch((e) => report(e, "reveal"));
  }, []);

  /** "View history" on a piece/file: jump to Versions filtered by that file. */
  const viewHistory = useCallback(async (path: string) => {
    useUiConfigStore.getState().setDomain("versions");
    await useVersionsStore.getState().setFilters({ path });
  }, []);

  /** Switch to Structure, select the file's folder and highlight the piece. */
  const revealOnCanvas = useCallback(async (path: string) => {
    useUiConfigStore.getState().setDomain("structure");
    await selectFolder(dirname(path));
    useStructureStore.getState().setSelection([path]);
  }, [selectFolder]);

  return { revealOnCanvas, move, newFile, newFolder, rename, remove, openInExternalEditor, revealOnDisk, viewHistory };
}
