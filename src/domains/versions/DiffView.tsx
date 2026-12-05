import { FileText } from "lucide-react";
import type { FileDiff } from "@/state";
import type { parseUnifiedDiff } from "@/lib/diff";
import { cn } from "@/lib/utils";

type ParsedDiff = ReturnType<typeof parseUnifiedDiff>;

/** Read-only diff for one file: dual line numbers, add/del tinting, hunk dividers. The parsed diff is supplied by the caller. */
export function DiffView({ file, diff: d, onOpen }: { file: FileDiff; diff: ParsedDiff; onOpen: (path: string) => void }) {
  return (
    <div className="overflow-hidden rounded-card border border-border bg-card">
      <button onClick={() => onOpen(file.path)} className="flex w-full items-center gap-2 border-b border-border bg-field px-3 py-2 text-left text-xs hover:bg-hover">
        <FileText size={13} className="text-muted" />
        <span className="font-mono">{file.path}</span>
        <span className="ml-auto font-mono text-[11px] text-muted">+{d.additions} −{d.deletions}</span>
      </button>
      {d.hunks.length === 0 && <p className="px-4 py-5 text-xs text-muted">{file.canvas ? "Only the canvas layout changed." : "No text changes."}</p>}
      {d.hunks.map((h, i) => (
        <div key={i}>
          {h.gapBefore > 0 && <div className="border-y border-border bg-field px-14 py-1 text-[11px] text-faint">··· {h.gapBefore} unchanged line{h.gapBefore > 1 ? "s" : ""}</div>}
          {h.lines.map((l, j) => (
            <div key={j} className={cn("grid grid-cols-[44px_44px_18px_1fr] text-[13.5px] leading-[1.65]", l.type === "add" && "bg-add-bg", l.type === "del" && "bg-del-bg")}>
              <span className="select-none px-1 py-1 text-right font-mono text-[10px] text-faint">{l.oldNo ?? ""}</span>
              <span className="select-none px-1 py-1 text-right font-mono text-[10px] text-faint">{l.newNo ?? ""}</span>
              <span className={cn("select-none py-1 text-center", l.type === "add" ? "text-add-fg" : l.type === "del" ? "text-del-fg" : "text-transparent")}>{l.type === "add" ? "+" : l.type === "del" ? "−" : "·"}</span>
              <span className={cn("whitespace-pre-wrap break-words py-1 pr-4 font-serif", l.type === "del" && "text-del-fg")}>{l.text || " "}</span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
