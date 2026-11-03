import { useConflictResolution } from "@/hooks";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";

/** Minimal v1 resolver: keep mine / keep disk (anything richer is deferred to v2). */
export function ConflictModal() {
  const { active, keepMine, keepDisk, later, conflicts } = useConflictResolution();
  // The modal only auto-opens for conflicts the user asked to review or that just arrived.
  return (
    <Dialog open={active !== null && conflicts.length > 0} onOpenChange={(v) => { if (!v && active) later(active.path); }}>
      {active && (
        <DialogContent title="This file changed outside MosaicPlus" description={active.path}>
          <div className="space-y-4 px-5 py-4">
            <p className="text-[13px] leading-relaxed text-muted">
              {active.kind === "DeletedExternally"
                ? "The file was deleted on disk while you had unsaved edits. Keep your text to recreate it, or accept the deletion."
                : "Another program saved this file while you had unsaved edits here. Choose which version to keep."}
            </p>
            <div className="flex justify-end gap-2">
              <Button variant="ghost" onClick={() => later(active.path)}>Decide later</Button>
              <Button onClick={() => void keepDisk(active.path)}>{active.kind === "DeletedExternally" ? "Accept deletion" : "Keep version on disk"}</Button>
              <Button variant="primary" onClick={() => void keepMine(active.path)}>Keep my version</Button>
            </div>
          </div>
        </DialogContent>
      )}
    </Dialog>
  );
}
