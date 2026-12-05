import { useCallback } from "react";
import { useRestoreVersion } from "@/hooks";

const MESSAGE =
  "Restore the working tree to this commit?\n\nUncommitted changes are saved to a safety snapshot first. HEAD does not move and nothing is committed.";

/** Single place that asks for confirmation before restoring a commit into the working tree. */
export function useConfirmedRestore() {
  const restore = useRestoreVersion();
  return useCallback(
    (commitId: string) => {
      if (window.confirm(MESSAGE)) void restore(commitId);
    },
    [restore],
  );
}
