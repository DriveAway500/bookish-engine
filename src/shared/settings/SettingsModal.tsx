import { useEffect, useState } from "react";
import { useProjectStore, useUiConfigStore, type Theme } from "@/state";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Input } from "@/shared/ui/misc";
import { Switch } from "@/shared/ui/switch";
import { cn } from "@/lib/utils";

export function SettingsModal({ open, onOpenChange }: { open: boolean; onOpenChange: (v: boolean) => void }) {
  const settings = useUiConfigStore((s) => s.settings);
  const theme = useUiConfigStore((s) => s.theme);
  const author = useProjectStore((s) => s.author);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");

  useEffect(() => { if (open) { setName(author?.name ?? settings.authorName); setEmail(author?.email ?? settings.authorEmail); } }, [open, author, settings]);

  const save = () => {
    if (name.trim() && email.trim()) useProjectStore.getState().setAuthor({ name: name.trim(), email: email.trim() });
    onOpenChange(false);
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title="Settings">
        <div className="space-y-5 px-5 py-4">
          <section className="space-y-2">
            <h3 className="text-xs font-medium text-muted">Author of new versions</h3>
            <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="Name" />
            <Input value={email} onChange={(e) => setEmail(e.target.value)} placeholder="Email" type="email" />
          </section>
          <section className="space-y-2">
            <h3 className="text-xs font-medium text-muted">Theme</h3>
            <div className="inline-flex rounded-input border border-border p-0.5">
              {(["system", "light", "dark"] as Theme[]).map((t) => (
                <button key={t} onClick={() => useUiConfigStore.getState().setTheme(t)} className={cn("rounded px-3 py-1 text-xs capitalize", theme === t ? "bg-soft font-medium text-accent" : "text-muted hover:text-fg")}>{t}</button>
              ))}
            </div>
          </section>
          <section>
            <Switch checked={settings.advancedMode} onCheckedChange={(v) => useUiConfigStore.getState().updateSettings({ advancedMode: v })} label="Advanced mode (extra commit actions)" />
          </section>
          <div className="flex justify-end gap-2">
            <Button onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button variant="primary" onClick={save}>Save</Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
