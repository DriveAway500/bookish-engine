import { useEffect, useState } from "react";
import { useCommitFlow } from "@/hooks";
import { useUiConfigStore, useVersionsStore } from "@/state";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Spinner } from "@/shared/ui/misc";

export function CreateVersionModal() {
  const open = useVersionsStore((s) => s.createOpen);
  const { author, changedFiles, busy, submit } = useCommitFlow();
  const advanced = useUiConfigStore((s) => s.settings.advancedMode);
  const [msg, setMsg] = useState("");
  useEffect(() => { if (open) setMsg(""); }, [open]);
  const close = (v: boolean) => useVersionsStore.getState().setCreateOpen(v);

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent title="Create version" description="Fold the current changes into a named point in history.">
        <div className="space-y-4 px-5 py-4">
          <div>
            <textarea
              autoFocus value={msg} onChange={(e) => setMsg(e.target.value)} rows={3} placeholder="What changed? e.g. Give the house a memory"
              onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter" && msg.trim() && author) void submit(msg).then((ok) => ok && close(false)); }}
              className="w-full resize-none rounded-input border border-border bg-card p-3 font-serif text-[15px] outline-none focus:border-accent"
            />
            <p className="mt-1.5 text-xs text-muted">
              {author ? <>Author: {author.name} &lt;{author.email}&gt;</> : <span className="text-danger">No author configured — open Settings from the avatar menu to set one.</span>}
            </p>
          </div>
          <div>
            <p className="mb-1.5 text-xs font-medium text-muted">{changedFiles.length} changed file{changedFiles.length === 1 ? "" : "s"}</p>
            <ul className="scroll-y max-h-44 rounded-card border border-border bg-card">
              {changedFiles.map((f) => (
                <li key={f.path} className="flex items-center gap-2 border-b border-border px-3 py-1.5 text-xs last:border-0">
                  <input type="checkbox" checked disabled aria-label={`Include ${f.path}`} className="accent-[var(--accent)]" />
                  <span className="truncate font-mono">{f.path}</span>
                  <span className="ml-auto text-faint">{f.change}</span>
                </li>
              ))}
              {changedFiles.length === 0 && <li className="px-3 py-4 text-center text-xs text-muted">No changes to include.</li>}
            </ul>
            {advanced && <p className="mt-1 text-[11px] text-faint">Partial versions need backend support; every changed file is included for now.</p>}
          </div>
          <div className="flex justify-end gap-2">
            <Button onClick={() => close(false)}>Cancel</Button>
            <Button variant="primary" disabled={!msg.trim() || !author || busy || changedFiles.length === 0} onClick={async () => { if (await submit(msg)) close(false); }}>
              {busy && <Spinner className="border-white/40 border-t-white" />} Create version
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
