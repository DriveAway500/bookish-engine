import { useEffect, useMemo, useRef, useState } from "react";
import { FileText, GitCommit, Search, Settings as SettingsIcon, Moon } from "lucide-react";
import { useProjectStore, useUiConfigStore, useVersionsStore } from "@/state";
import { useFileOps, useOpenFile } from "@/hooks";
import { Kbd } from "@/shared/ui/misc";
import { basename, dirname, isHidden, isMarkdown, isProjectMetadataPath } from "@/lib/paths";
import { cn } from "@/lib/utils";

type Hit = { key: string; icon: typeof FileText; title: string; sub?: string; run: () => void };

/** Layer 1 search: files, commits (already loaded) and settings. Cmd/Ctrl+K focuses it. */
export function SearchPalette({ onOpenSettings }: { onOpenSettings: () => void }) {
  const [q, setQ] = useState("");
  const [focused, setFocused] = useState(false);
  const [cursor, setCursor] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const tree = useProjectStore((s) => s.tree);
  const log = useVersionsStore((s) => s.log);
  const openFile = useOpenFile();
  const ops = useFileOps();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { e.preventDefault(); input.current?.focus(); input.current?.select(); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const hits = useMemo<Hit[]>(() => {
    const ql = q.trim().toLowerCase();
    if (!ql) return [];
    const files: Hit[] = tree
      .filter((e) => e.kind === "File" && !isHidden(e.path) && !isProjectMetadataPath(e.path) && e.path.toLowerCase().includes(ql))
      .slice(0, 6)
      .map((e) => ({ key: "f" + e.path, icon: FileText, title: basename(e.path), sub: dirname(e.path), run: () => { if (isMarkdown(e.path)) void openFile(e.path); else void ops.revealOnDisk(e.path); } }));
    const commits: Hit[] = log
      .filter((c) => c.message.toLowerCase().includes(ql) || c.short_id.startsWith(ql))
      .slice(0, 4)
      .map((c) => ({
        key: "c" + c.id, icon: GitCommit, title: c.message, sub: c.short_id,
        run: () => { useUiConfigStore.getState().setDomain("versions"); void useVersionsStore.getState().selectCommit(c.id); },
      }));
    const settings: Hit[] = [
      { key: "s-settings", icon: SettingsIcon, title: "Settings", sub: "Author, advanced mode", run: onOpenSettings },
      { key: "s-theme", icon: Moon, title: "Toggle dark theme", sub: "Appearance", run: () => { const u = useUiConfigStore.getState(); u.setTheme(document.documentElement.classList.contains("dark") ? "light" : "dark"); } },
    ].filter((s) => s.title.toLowerCase().includes(ql) || s.sub.toLowerCase().includes(ql));
    return [...files, ...commits, ...settings];
  }, [q, tree, log, openFile, ops, onOpenSettings]);

  const choose = (h: Hit | undefined) => { if (!h) return; h.run(); setQ(""); input.current?.blur(); };

  return (
    <div className="relative flex-1">
      <div className="flex h-8 items-center gap-2 rounded-card bg-field px-3 text-muted focus-within:outline focus-within:outline-1 focus-within:outline-accent">
        <Search size={14} />
        <input
          ref={input}
          value={q}
          onChange={(e) => { setQ(e.target.value); setCursor(0); }}
          onFocus={() => setFocused(true)}
          onBlur={() => setTimeout(() => setFocused(false), 120)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") { e.preventDefault(); setCursor((c) => Math.min(c + 1, hits.length - 1)); }
            if (e.key === "ArrowUp") { e.preventDefault(); setCursor((c) => Math.max(c - 1, 0)); }
            if (e.key === "Enter") choose(hits[cursor]);
            if (e.key === "Escape") { setQ(""); input.current?.blur(); }
          }}
          placeholder="Search files, commits, settings..."
          aria-label="Search"
          className="min-w-0 flex-1 bg-transparent text-[13px] text-fg outline-none placeholder:text-muted"
        />
        <Kbd>⌘ K</Kbd>
      </div>
      {focused && q.trim() && (
        <ul className="absolute left-0 right-0 top-10 z-40 max-h-[340px] animate-pop overflow-auto rounded-card border border-border bg-card p-1 shadow-[0_8px_24px_rgba(30,40,30,.14)]">
          {hits.map((h, i) => (
            <li key={h.key}>
              <button
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => choose(h)}
                onMouseEnter={() => setCursor(i)}
                className={cn("flex w-full items-center gap-2.5 rounded-input px-2 py-1.5 text-left", i === cursor && "bg-hover")}
              >
                <h.icon size={14} className="shrink-0 text-muted" />
                <span className="truncate">{h.title}</span>
                {h.sub && <span className="ml-auto shrink-0 truncate font-mono text-[11px] text-faint">{h.sub}</span>}
              </button>
            </li>
          ))}
          {hits.length === 0 && <li className="px-3 py-4 text-center text-muted">Nothing matches “{q}”.</li>}
        </ul>
      )}
    </div>
  );
}
