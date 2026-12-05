import { FileText } from "lucide-react";
import type { FileDiff } from "@/state";
import type { parseUnifiedDiff } from "@/lib/diff";
import { cn } from "@/lib/utils";

type ParsedDiff = ReturnType<typeof parseUnifiedDiff>;

/** Read-only diff for one visible document file. */
export function DiffView({
  file,
  diff: parsed,
  onOpen,
}: {
  file: FileDiff;
  diff: ParsedDiff;
  onOpen: (path: string) => void;
}) {
  return (
    <div className="overflow-hidden rounded-card border border-border bg-card">
      <button
        onClick={() => onOpen(file.path)}
        className="flex w-full min-w-0 items-center gap-2 border-b border-border bg-field px-3 py-2 text-left text-xs hover:bg-hover"
      >
        <FileText size={13} className="shrink-0 text-muted" />
        <span className="min-w-0 flex-1 truncate font-mono">{file.path}</span>
        <span className="shrink-0 font-mono text-[11px] text-muted">+{parsed.additions} −{parsed.deletions}</span>
      </button>
      {parsed.hunks.length === 0 && (
        <p className="px-4 py-5 text-xs text-muted">
          {file.canvas ? "Only the canvas layout changed." : "No text changes in this file."}
        </p>
      )}
      {parsed.hunks.map((hunk, hunkIndex) => (
        <div key={hunkIndex}>
          {hunk.gapBefore > 0 && (
            <div className="border-y border-border bg-field px-14 py-1 text-[11px] text-faint">
              ··· {hunk.gapBefore} unchanged line{hunk.gapBefore > 1 ? "s" : ""}
            </div>
          )}
          {hunk.lines.map((line, lineIndex) => (
            <div
              key={lineIndex}
              className={cn(
                "grid grid-cols-[44px_44px_18px_1fr] text-[13.5px] leading-[1.65]",
                line.type === "add" && "bg-add-bg",
                line.type === "del" && "bg-del-bg",
              )}
            >
              <span className="select-none px-1 py-1 text-right font-mono text-[10px] text-faint">{line.oldNo ?? ""}</span>
              <span className="select-none px-1 py-1 text-right font-mono text-[10px] text-faint">{line.newNo ?? ""}</span>
              <span
                className={cn(
                  "select-none py-1 text-center",
                  line.type === "add" ? "text-add-fg" : line.type === "del" ? "text-del-fg" : "text-transparent",
                )}
              >
                {line.type === "add" ? "+" : line.type === "del" ? "−" : "·"}
              </span>
              <span className={cn("whitespace-pre-wrap break-words py-1 pr-4 font-serif", line.type === "del" && "text-del-fg")}>
                {line.text || " "}
              </span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
