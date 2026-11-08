import { useCallback } from "react";
import { toast } from "sonner";
import {
  useBookStore,
  useEditorStore,
  useNoticesStore,
  useProjectStore,
  useStructureStore,
  useUiConfigStore,
  useVersionsStore,
} from "@/state";
import { basename, dirname, join, uniqueName } from "@/lib/paths";
import { openExternal, revealInFileManager } from "@/platform/opener";
import { useOpenFile } from "./useOpenFile";
import { useSelectFolder } from "./useSelectFolder";

/** File-system operations plus the path references owned by frontend stores. */
export function useFileOps() {
  const openFile = useOpenFile();
  const selectFolder = useSelectFolder();
  const report = useCallback((error: unknown, context: string) => useNoticesStore.getState().report(error, context), []);
  const existing = useCallback(() => new Set(useProjectStore.getState().tree.map((entry) => entry.path)), []);

  const newFile = useCallback(async (folder: string, name?: string) => {
    const path = name
      ? join(folder, name.endsWith(".md") ? name : `${name}.md`)
      : uniqueName(folder, "untitled", ".md", existing());
    try {
      await useProjectStore.getState().createFile(path);
      await openFile(path);
      return path;
    } catch (error) {
      report(error, "new-file");
      throw error;
    }
  }, [openFile, existing, report]);

  const newFolder = useCallback(async (parent: string, name: string) => {
    try {
      await useProjectStore.getState().createFolder(join(parent, name));
    } catch (error) {
      report(error, "new-folder");
      throw error;
    }
  }, [report]);

  const remapReferences = useCallback((from: string, to: string) => {
    useEditorStore.getState().renamePaths(from, to);
    useStructureStore.getState().renamePaths(from, to);
    useBookStore.getState().renamePaths(from, to);
    useUiConfigStore.getState().renamePaths(from, to);
  }, []);

  const rename = useCallback(async (from: string, newName: string) => {
    const to = join(dirname(from), newName);
    if (to === from) return;
    try {
      await useProjectStore.getState().renamePath(from, to);
      remapReferences(from, to);
    } catch (error) {
      report(error, "rename");
      throw error;
    }
  }, [remapReferences, report]);

  /** Move/rename to an arbitrary project-relative path. */
  const move = useCallback(async (from: string, to: string) => {
    const normalizedTo = to.replace(/^\/+/, "");
    if (normalizedTo === from || !normalizedTo.trim()) return;
    try {
      await useProjectStore.getState().renamePath(from, normalizedTo);
      remapReferences(from, normalizedTo);
    } catch (error) {
      report(error, "move");
      throw error;
    }
  }, [remapReferences, report]);

  const remove = useCallback(async (path: string) => {
    try {
      await useEditorStore.getState().closePaths(path);
      await useProjectStore.getState().deletePath(path);
      useStructureStore.getState().removePaths(path);
      useBookStore.getState().removePaths(path);
      useUiConfigStore.getState().removePaths(path);
      toast.success(`Moved ${basename(path)} to trash`);
      return true;
    } catch (error) {
      report(error, "delete");
      return false;
    }
  }, [report]);

  const openInExternalEditor = useCallback(async (path: string) => {
    const root = useProjectStore.getState().info?.path;
    if (root) await openExternal(root, path).catch((error) => report(error, "external"));
  }, [report]);
  const revealOnDisk = useCallback(async (path = "") => {
    const root = useProjectStore.getState().info?.path;
    if (root) await revealInFileManager(root, path).catch((error) => report(error, "reveal"));
  }, [report]);

  const viewHistory = useCallback(async (path: string) => {
    useUiConfigStore.getState().setDomain("versions");
    await useVersionsStore.getState().setFilters({ path });
  }, []);

  const revealOnCanvas = useCallback(async (path: string) => {
    useUiConfigStore.getState().setDomain("structure");
    await selectFolder(dirname(path));
    useStructureStore.getState().setSelection([path]);
  }, [selectFolder]);

  return { revealOnCanvas, move, newFile, newFolder, rename, remove, openInExternalEditor, revealOnDisk, viewHistory };
}
