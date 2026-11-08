import { useMemo, useState } from "react";
import { FileText, Search } from "lucide-react";
import { useProjectStore } from "@/state";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Input } from "@/shared/ui/misc";
import { basename, dirname, isHidden, isMarkdown, isProjectMetadataPath } from "@/lib/paths";

interface Props {
  open: boolean;
  onOpenChange: (v: boolean) => void;
  onPick: (path: string) => void;
  title?: string;
  exclude?: string[];
  markdownOnly?: boolean;
}

/** Search + list of project files. Used by the tabs "+" button and the Book "add file" action. */
export function FilePicker({ open, onOpenChange, onPick, title = "Open a file", exclude = [], markdownOnly = true }: Props) {
  const tree = useProjectStore((s) => s.tree);
  const [q, setQ] = useState("");
  const files = useMemo(() => {
    const ql = q.trim().toLowerCase();
    return tree
      .filter((e) => e.kind === "File" && !isHidden(e.path) && !exclude.includes(e.path) && !isProjectMetadataPath(e.path) && (markdownOnly ? isMarkdown(e.path) : true))
      .filter((e) => !ql || e.path.toLowerCase().includes(ql))
      .sort((a, b) => a.path.localeCompare(b.path));
  }, [tree, q, exclude, markdownOnly]);

  return (
    <Dialog open={open} onOpenChange={(v) => { if (!v) setQ(""); onOpenChange(v); }}>
      <DialogContent title={title}>
        <div className="px-5 pb-4 pt-3">
          <div className="relative">
            <Search size={14} className="absolute left-2.5 top-2.5 text-faint" />
            <Input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Filter files…" className="pl-8" />
          </div>
          <ul className="scroll-y mt-3 max-h-[320px] space-y-0.5">
            {files.map((f) => (
              <li key={f.path}>
                <button
                  onClick={() => { onPick(f.path); onOpenChange(false); setQ(""); }}
                  className="flex w-full items-center gap-2 rounded-input px-2 py-1.5 text-left hover:bg-hover"
                >
                  <FileText size={14} className="shrink-0 text-muted" />
                  <span className="truncate">{basename(f.path)}</span>
                  <span className="ml-auto truncate text-[11px] text-faint">{dirname(f.path)}</span>
                </button>
              </li>
            ))}
            {files.length === 0 && <li className="px-2 py-6 text-center text-muted">No files match “{q}”.</li>}
          </ul>
        </div>
      </DialogContent>
    </Dialog>
  );
}
