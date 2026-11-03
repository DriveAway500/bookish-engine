import { useCallback } from "react";
import { useProjectStore } from "@/state";
import { pickFolder } from "@/platform/dialog";

/** Open / create / clone flows shared by the ProjectPicker and the project menu. */
export function useProjectPicker() {
  const loading = useProjectStore((s) => s.loading);

  const openExisting = useCallback(async () => {
    const dir = await pickFolder("Open project");
    if (dir) await useProjectStore.getState().open(dir).catch(() => undefined);
  }, []);
  const createNew = useCallback(async () => {
    const dir = await pickFolder("Choose a folder for the new project");
    if (dir) await useProjectStore.getState().create(dir).catch(() => undefined);
  }, []);
  const cloneRepo = useCallback(async (url: string) => {
    const dir = await pickFolder("Clone into folder");
    if (dir) await useProjectStore.getState().clone(url, dir).catch(() => undefined);
  }, []);
  const closeProject = useCallback(() => useProjectStore.getState().close().catch(() => undefined), []);

  return { loading, openExisting, createNew, cloneRepo, closeProject };
}
