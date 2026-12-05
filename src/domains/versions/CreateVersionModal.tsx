import { useEffect, useMemo, useState } from "react";
import { useCommitFlow } from "@/hooks";
import { useVersionsStore } from "@/state";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Spinner } from "@/shared/ui/misc";
import { isInternalAppFile } from "./fileVisibility";

/** Commit dialog. File name kept so existing imports keep working. */
export function CreateVersionModal() {
  const open = useVersionsStore((state) => state.createOpen);
  const { author, changedFiles, busy, submit } = useCommitFlow();
  const [message, setMessage] = useState("");
  const visibleChangedFiles = useMemo(
    () => changedFiles.filter((file) => !isInternalAppFile(file.path)),
    [changedFiles],
  );

  useEffect(() => {
    if (open) setMessage("");
  }, [open]);

  const close = (value: boolean) => useVersionsStore.getState().setCreateOpen(value);
  // Keep the full changedFiles collection for commit eligibility and submission.
  // Filtering here affects presentation only; .mosaicplus metadata is still committed.
  const canSubmit = !!message.trim() && !!author && !busy && changedFiles.length > 0;
  const commit = async () => {
    if (canSubmit && (await submit(message))) close(false);
  };

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent title="Commit">
        <div className="space-y-4 px-5 py-4">
          <div>
            <textarea
              autoFocus
              value={message}
              onChange={(event) => setMessage(event.target.value)}
              rows={3}
              placeholder="Commit message"
              onKeyDown={(event) => {
                if ((event.metaKey || event.ctrlKey) && event.key === "Enter") void commit();
              }}
              className="w-full resize-none rounded-input border border-border bg-card p-3 font-serif text-[15px] outline-none focus:border-accent"
            />
            <p className="mt-1.5 text-xs text-muted">
              {author ? (
                <>Author: {author.name} &lt;{author.email}&gt;</>
              ) : (
                <span className="text-danger">No author configured. Set user.name and user.email in Settings.</span>
              )}
            </p>
          </div>

          <div>
            <p className="mb-1.5 text-xs font-medium text-muted">Document files ({visibleChangedFiles.length})</p>
            <ul className="scroll-y max-h-44 rounded-card border border-border bg-card">
              {visibleChangedFiles.map((file) => (
                <li key={file.path} className="flex items-center gap-2 border-b border-border px-3 py-1.5 text-xs last:border-0">
                  <span className="min-w-0 flex-1 truncate font-mono">{file.path}</span>
                  <span className="shrink-0 text-faint">{file.change}</span>
                </li>
              ))}
              {visibleChangedFiles.length === 0 && (
                <li className="px-3 py-4 text-center text-xs text-muted">
                  {changedFiles.length === 0
                    ? "Nothing to commit."
                    : "No document files to display. Application metadata will still be included."}
                </li>
              )}
            </ul>
          </div>

          <div className="flex justify-end gap-2">
            <Button onClick={() => close(false)}>Cancel</Button>
            <Button variant="primary" disabled={!canSubmit} onClick={() => void commit()}>
              {busy && <Spinner className="border-white/40 border-t-white" />} Commit
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
