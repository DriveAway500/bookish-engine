import { useCallback } from "react";
import { toast } from "sonner";
import { gitApi, MosaicBackendError } from "@/backend";
import { useProjectStore } from "@/state";
import { pickFolder } from "@/platform/dialog";

/** Open / create / clone flows shared by the ProjectPicker and the project menu. */
export function useProjectPicker() {
  const loading = useProjectStore((s) => s.loading);

  const runWithSwitchFallback = useCallback(async (operation: () => Promise<void>, retry: () => Promise<void>): Promise<boolean> => {
    const store = useProjectStore.getState();
    try {
      await operation();
      return true;
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      const cannotBeFixedByClosing = error instanceof MosaicBackendError
        && ["ALREADY_EXISTS", "NOT_A_PROJECT", "INVALID_PATH", "NOT_FOUND"].includes(error.code);
      if (store.info && !cannotBeFixedByClosing) {
        toast.error("Could not switch projects", {
          description: message,
          duration: 10000,
          action: {
            label: "Close anyway",
            onClick: () => {
              void (async () => {
                try { await useProjectStore.getState().close(true); await retry(); }
                catch (retryError) { toast.error("Could not open project", { description: retryError instanceof Error ? retryError.message : String(retryError) }); }
              })();
            },
          },
        });
      } else if (error instanceof MosaicBackendError && error.code === "ALREADY_EXISTS") {
        toast.error("Choose an empty folder", { description: "A new project can only be created in a folder that is missing or empty." });
      } else {
        toast.error("Could not open project", { description: message });
      }
      return false;
    }
  }, []);

  const openPath = useCallback(async (path: string) => {
    return runWithSwitchFallback(
      () => useProjectStore.getState().open(path),
      () => useProjectStore.getState().open(path),
    );
  }, [runWithSwitchFallback]);

  const openExisting = useCallback(async () => {
    const dir = await pickFolder("Open project");
    if (dir) await openPath(dir);
  }, [openPath]);

  const createNew = useCallback(async () => {
    const dir = await pickFolder("Choose a folder for the new project");
    if (!dir) return false;
    return runWithSwitchFallback(
      () => useProjectStore.getState().create(dir),
      () => useProjectStore.getState().create(dir),
    );
  }, [runWithSwitchFallback]);

  const cloneRepo = useCallback(async (url: string) => {
    const dir = await pickFolder("Clone into folder");
    if (!dir) return false;
    try {
      await gitApi.clone(url, dir);
      await openPath(dir);
      return true;
    } catch (error) {
      toast.error("Could not clone repository", { description: error instanceof Error ? error.message : String(error) });
      return false;
    }
  }, [openPath]);

  const closeProject = useCallback(async () => {
    try { await useProjectStore.getState().close(); }
    catch (error) {
      toast.error("Could not close project safely", {
        description: error instanceof Error ? error.message : String(error),
        duration: 10000,
        action: { label: "Close anyway", onClick: () => { void useProjectStore.getState().close(true).catch((e) => toast.error("Could not close project", { description: e instanceof Error ? e.message : String(e) })); } },
      });
    }
  }, []);

  return { loading, openExisting, openPath, createNew, cloneRepo, closeProject };
}
