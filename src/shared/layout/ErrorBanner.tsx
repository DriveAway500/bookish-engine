import { AlertTriangle, X } from "lucide-react";
import { useConflictsStore, useNoticesStore, useStructureStore } from "@/state";
import { Button } from "@/shared/ui/button";

/** Top-of-domain banners (Rule 5): backend errors and pending conflicts. */
export function ErrorBanner() {
  const banner = useNoticesStore((s) => s.banner);
  const dismiss = useNoticesStore((s) => s.dismiss);
  const conflicts = useConflictsStore((s) => s.conflicts);
  const setActive = useConflictsStore((s) => s.setActive);
  return (
    <>
      {banner && (
        <div role="alert" className="flex items-center gap-2 border-b border-danger/30 bg-del-bg px-4 py-2 text-xs text-del-fg">
          <AlertTriangle size={14} className="shrink-0" />
          <span className="min-w-0 flex-1"><strong className="font-semibold">{banner.code.replace("_", " ").toLowerCase()}</strong> — {banner.message}</span>
          {banner.code === "INVALID_METADATA" && banner.context?.startsWith("canvas") && (
            <Button size="sm" onClick={() => void useStructureStore.getState().recreateFromVirtualLayout()}>
              Recreate canvas
            </Button>
          )}
          <button onClick={dismiss} className="rounded p-0.5 hover:bg-black/5" aria-label="Dismiss"><X size={14} /></button>
        </div>
      )}
      {conflicts.length > 0 && (
        <div role="alert" className="flex items-center gap-2 border-b border-amber/40 bg-soft px-4 py-2 text-xs">
          <AlertTriangle size={14} className="shrink-0 text-amber" />
          <span>{conflicts.length} file{conflicts.length > 1 ? "s" : ""} changed on disk while you were editing.</span>
          <Button size="sm" className="ml-auto" onClick={() => setActive(conflicts[0].path)}>Review</Button>
        </div>
      )}
    </>
  );
}
