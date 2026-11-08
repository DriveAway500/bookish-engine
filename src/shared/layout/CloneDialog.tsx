import { useState } from "react";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Input } from "@/shared/ui/misc";
import { useProjectPicker } from "@/hooks";

export function CloneDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (v: boolean) => void }) {
  const [url, setUrl] = useState("");
  const { cloneRepo, loading } = useProjectPicker();
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title="Clone a project" description="Paste the repository address, then choose where to put it.">
        <div className="space-y-4 px-5 py-4">
          <Input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://…/the-quiet-atlas.git" />
          <div className="flex justify-end gap-2">
            <Button onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button variant="primary" disabled={!url.trim() || loading} onClick={async () => { if (await cloneRepo(url.trim())) onOpenChange(false); }}>
              Choose folder and clone
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
