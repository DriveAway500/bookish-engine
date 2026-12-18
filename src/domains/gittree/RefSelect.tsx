import { useEffect, useId, useMemo, useRef, useState } from "react";
import { AlertCircle, Check, ChevronDown, Loader2, Search } from "lucide-react";
import { selectVisibleLog, useGitTreeStore, useVersionsStore, type RefCheck, type RefSide } from "@/state";
import { REF_EMPTY_TREE, REF_INDEX, REF_WORKING_TREE } from "@/backend/types";
import { cn } from "@/lib/utils";
import { refLabel } from "./refs";

interface Option { spec: string; label: string; hint: string; group: string; disabled?: boolean }

/** Combobox for one side of the comparison: special snapshots, branches, tags, recent commits or any revision. */
export function RefSelect({ side, value, check, onCommit }: { side: RefSide; value: string; check: RefCheck; onCommit: (spec: string) => void }) {
  const refs = useGitTreeStore((s) => s.refs);
  const log = useVersionsStore(selectVisibleLog);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const listId = useId();
  const unborn = refs?.head.unborn ?? false;

  const options = useMemo<Option[]>(() => {
    const out: Option[] = [
      { spec: "HEAD", label: "HEAD", hint: unborn ? "no commits yet" : refs?.head.branch ?? "detached", group: "Snapshots", disabled: unborn },
      { spec: REF_INDEX, label: "Index", hint: "staged changes", group: "Snapshots" },
      { spec: REF_WORKING_TREE, label: "Working Tree", hint: "files on disk", group: "Snapshots" },
      { spec: REF_EMPTY_TREE, label: "Empty tree", hint: "before the first file", group: "Snapshots" },
    ];
    for (const b of refs?.branches ?? []) out.push({ spec: b.spec, label: b.name, hint: b.short_id, group: "Branches" });
    for (const b of refs?.remote_branches ?? []) out.push({ spec: b.spec, label: b.name, hint: b.short_id, group: "Remote branches" });
    for (const t of refs?.tags ?? []) out.push({ spec: t.spec, label: t.name, hint: t.short_id, group: "Tags" });
    for (const c of log.slice(0, 30)) out.push({ spec: c.id, label: c.message.split("\n")[0] || c.short_id, hint: c.short_id, group: "Recent commits" });
    return out;
  }, [refs, log, unborn]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = q ? options.filter((o) => `${o.label} ${o.hint} ${o.spec}`.toLowerCase().includes(q)) : options;
    const custom = q && !options.some((o) => o.spec.toLowerCase() === q || o.label.toLowerCase() === q)
      ? [{ spec: query.trim(), label: `Use “${query.trim()}”`, hint: "revision", group: "Custom" } as Option]
      : [];
    return [...list, ...custom];
  }, [options, query]);

  useEffect(() => setActive(0), [query, open]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => { if (!root.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("pointerdown", away);
    input.current?.focus();
    return () => document.removeEventListener("pointerdown", away);
  }, [open]);

  const choose = (o: Option | undefined) => {
    if (!o || o.disabled) return;
    setOpen(false);
    setQuery("");
    if (o.spec !== value) onCommit(o.spec);
  };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((i) => Math.min(shown.length - 1, i + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((i) => Math.max(0, i - 1)); }
    else if (e.key === "Enter") { e.preventDefault(); choose(shown[active]); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setOpen(false); }
  };

  const isBase = side === "base";
  const resolved = check.resolved;
  const detail = resolved?.kind === "commit" ? `${resolved.short_id} · ${resolved.summary ?? ""}` : null;
  let lastGroup = "";

  return (
    <div ref={root} className="relative">
      <div className="mb-1 flex items-center gap-1.5">
        <span
          className={cn(
            "inline-flex h-[18px] items-center gap-1 rounded-input px-1.5 text-[10px] font-semibold uppercase tracking-[0.08em]",
            isBase ? "border border-border text-muted" : "bg-accent text-bg",
          )}
        >
          <span aria-hidden>{isBase ? "−" : "+"}</span>{isBase ? "Base" : "Target"}
        </span>
        <span className="text-[10.5px] text-faint">{isBase ? "compare from" : "compare to"}</span>
        {check.state === "checking" && <Loader2 size={11} className="animate-spin text-faint" aria-label="Checking" />}
      </div>
      <button
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={`${isBase ? "Base" : "Target"} reference: ${refLabel(value)}`}
        aria-invalid={check.state === "error"}
        onClick={() => setOpen((o) => !o)}
        className={cn(
          "flex h-9 w-full items-center gap-2 rounded-input border bg-field px-2.5 text-left text-[13px] hover:border-faint focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent",
          check.state === "error" ? "border-danger" : "border-border",
        )}
      >
        <span className="min-w-0 flex-1 truncate font-medium">{refLabel(value)}</span>
        {detail && <span className="hidden max-w-[45%] truncate text-[11px] text-muted min-[340px]:block">{detail}</span>}
        <ChevronDown size={14} className="shrink-0 text-muted" />
      </button>
      {check.state === "error" && (
        <p role="alert" className="mt-1 flex items-start gap-1 text-[11.5px] text-danger"><AlertCircle size={12} className="mt-0.5 shrink-0" /><span className="break-words">{check.message}</span></p>
      )}
      {open && (
        <div className="absolute left-0 right-0 top-full z-30 mt-1 overflow-hidden rounded-card border border-border bg-card shadow-lg" onKeyDown={onKey}>
          <div className="flex items-center gap-2 border-b border-border px-2.5 py-1.5">
            <Search size={13} className="text-muted" />
            <input
              ref={input}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Branch, tag, commit or HEAD~2…"
              aria-label={`Search ${side} references`}
              aria-controls={listId}
              aria-activedescendant={shown[active] ? `${listId}-${active}` : undefined}
              className="h-6 min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint"
            />
          </div>
          <ul id={listId} role="listbox" aria-label={`${isBase ? "Base" : "Target"} references`} className="scroll-y max-h-64 py-1">
            {shown.length === 0 && <li className="px-3 py-3 text-xs text-muted">Nothing matches.</li>}
            {shown.map((o, i) => {
              const header = o.group !== lastGroup ? o.group : null;
              lastGroup = o.group;
              return (
                <li key={`${o.group}:${o.spec}`} role="presentation">
                  {header && <div className="px-3 pb-0.5 pt-1.5 text-[10px] font-semibold uppercase tracking-[0.1em] text-faint">{header}</div>}
                  <div
                    id={`${listId}-${i}`}
                    role="option"
                    aria-selected={o.spec === value}
                    aria-disabled={o.disabled}
                    onPointerEnter={() => setActive(i)}
                    onClick={() => choose(o)}
                    className={cn("flex cursor-pointer items-center gap-2 px-3 py-1.5 text-[13px]", i === active && "bg-hover", o.disabled && "cursor-not-allowed opacity-50")}
                  >
                    <span className="min-w-0 flex-1 truncate">{o.label}</span>
                    <span className="max-w-[40%] shrink-0 truncate font-mono text-[10.5px] text-muted">{o.hint}</span>
                    {o.spec === value && <Check size={12} className="shrink-0 text-accent" />}
                  </div>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}
