import { useState } from "react";
import { AlertTriangle, Check, Columns2, ExternalLink, FileText, Image as ImageIcon, Maximize2, Minimize2, X } from "lucide-react";
import { useEditorStore, useUiConfigStore } from "@/state";
import { useFileOps } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { Eyebrow, Spinner } from "@/shared/ui/misc";
import { EditorBody } from "./EditorBody";
import { MarkdownPreview } from "./MarkdownPreview";
import { ImageView } from "./ImageView";
import { breadcrumbOf, dirname, isImage } from "@/lib/paths";
import { countWords } from "@/lib/words";

type Mode = "write" | "split" | "preview";
const NEXT: Record<Mode, Mode> = { write: "split", split: "preview", preview: "write" };

/** Layer 4 — global editor. Closing the panel never closes tabs. */
export function EditorPanel() {
  const tab = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId) ?? null);
  const buffer = useEditorStore((s) => (s.activeTabId ? s.buffers[s.activeTabId] : "")) ?? "";
  const save = useEditorStore((s) => (s.activeTabId ? s.saveState[s.activeTabId] : "clean"));
  const maximized = useUiConfigStore((s) => s.editorMaximized);
  const ops = useFileOps();
  const [mode, setMode] = useState<Mode>("write");
  if (!tab) return null;

  const image = isImage(tab.path);
  const view: Mode = image ? "write" : mode;
  const Icon = image ? ImageIcon : FileText;

  const status = { clean: "Saved", pending: "Unsaved", saving: "Saving…", error: "Could not save" }[save ?? "clean"];

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Editor">
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-border px-4">
        <div className="flex min-w-0 items-center gap-2.5">
          <Icon size={15} className="shrink-0 text-accent" />
          <span className="truncate text-[13px] font-semibold">{tab.label}</span>
        </div>
        <div className="flex items-center gap-0.5 text-muted">
          {!image && <Button variant="ghost" size="icon" title={`View: ${mode} (click to change)`} onClick={() => setMode(NEXT[mode])} aria-label="Toggle preview"><Columns2 size={15} /></Button>}
          <Button variant="ghost" size="icon" title={maximized ? "Exit focus mode" : "Focus mode"} onClick={() => useUiConfigStore.getState().setEditorMaximized(!maximized)} aria-label="Focus mode">
            {maximized ? <Minimize2 size={15} /> : <Maximize2 size={15} />}
          </Button>
          <Button variant="ghost" size="icon" title="Close editor panel" onClick={() => useUiConfigStore.getState().setEditorVisible(false)} aria-label="Close editor panel"><X size={16} /></Button>
        </div>
      </header>

      {tab.kind === "parallel" && (
        <div className="flex items-center gap-2 border-b border-amber/40 bg-soft px-4 py-2 text-xs">
          <AlertTriangle size={14} className="text-amber" />
          <span>Parallel version · <span className="font-mono">{tab.hash ?? "—"}</span> · read-only</span>
          <Button size="sm" className="ml-auto" onClick={() => void useEditorStore.getState().returnToPresent(tab.id)}>Return to present</Button>
        </div>
      )}

      <div className="px-7 pb-3 pt-5"><Eyebrow className="tracking-[0.1em]">{breadcrumbOf(tab.currentPath ?? tab.path)}</Eyebrow></div>

      <div className="flex min-h-0 flex-1">
        <div className={image || view === "preview" ? "hidden" : "flex min-w-0 flex-1"} aria-hidden={image || view === "preview"}>
          <EditorBody tabId={tab.id} readOnly={tab.readOnly} visible={!image && view !== "preview"} />
        </div>
        {image && <ImageView key={tab.path} path={tab.path} label={tab.label} />}
        {view === "split" && <div className="w-px bg-border" />}
        {view !== "write" && <div className="min-w-0 flex-1"><MarkdownPreview source={buffer} baseDir={dirname(tab.currentPath ?? tab.path)} /></div>}
      </div>

      <footer className="flex h-9 shrink-0 items-center justify-between border-t border-border px-4 text-xs text-muted">
        {image ? <span>Read-only image</span> : (
          <span className="flex items-center gap-2">
            {countWords(buffer)} words
            <span className="flex items-center gap-1" aria-live="polite">
              {save === "clean" ? <Check size={12} /> : save === "saving" ? <Spinner /> : null}
              {status}
            </span>
          </span>
        )}
        <button onClick={() => void ops.openInExternalEditor(tab.currentPath ?? tab.path)} className="flex items-center gap-1 hover:text-fg">
          {image ? "External viewer" : "External editor"} <ExternalLink size={12} />
        </button>
      </footer>
    </section>
  );
}
