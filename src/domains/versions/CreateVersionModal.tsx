import { useEffect, useState } from "react";
import { useCommitFlow } from "@/hooks";
import { useVersionsStore } from "@/state";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Spinner } from "@/shared/ui/misc";

/** Commit dialog. File name kept so existing imports keep working. */
export function CreateVersionModal() {
  const open = useVersionsStore((s) => s.createOpen);
  const { author, changedFiles, busy, submit } = useCommitFlow();
  const [msg, setMsg] = useState("");
  useEffect(() => { if (open) setMsg(""); }, [open]);
  const close = (v: boolean) => useVersionsStore.getState().setCreateOpen(v);

  const canSubmit = !!msg.trim() && !!author && !busy && changedFiles.length > 0;
  const commit = async () => { if (canSubmit && (await submit(msg))) close(false); };

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent title="Commit">
        <div className="space-y-4 px-5 py-4">
          <div>
            <textarea
              autoFocus value={msg} onChange={(e) => setMsg(e.target.value)} rows={3} placeholder="Commit message"
              onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") void commit(); }}
              className="w-full resize-none rounded-input border border-border bg-card p-3 font-serif text-[15px] outline-none focus:border-accent"
            />
            <p className="mt-1.5 text-xs text-muted">
              {author ? <>Author: {author.name} &lt;{author.email}&gt;</> : <span className="text-danger">No author configured. Set user.name and user.email in Settings.</span>}
            </p>
          </div>
          <div>
            <p className="mb-1.5 text-xs font-medium text-muted">Changes ({changedFiles.length})</p>
            <ul className="scroll-y max-h-44 rounded-card border border-border bg-card">
              {changedFiles.map((f) => (
                <li key={f.path} className="flex items-center gap-2 border-b border-border px-3 py-1.5 text-xs last:border-0">
                  <span className="truncate font-mono">{f.path}</span>
                  <span className="ml-auto text-faint">{f.change}</span>
                </li>
              ))}
              {changedFiles.length === 0 && <li className="px-3 py-4 text-center text-xs text-muted">Nothing to commit.</li>}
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
