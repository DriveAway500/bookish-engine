import { GitBranch, PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { useGitTreeStore, useProjectStore, useVersionsStore } from "@/state";
import { Button } from "@/shared/ui/button";
import { Section } from "./parts";
import { ComparisonSection } from "./ComparisonSection";
import { FilterSection, NavigationSection } from "./FilterSection";
import { HistoryList } from "./HistorySection";
import { SelectionFooter } from "./SelectionFooter";
import { useState } from "react";

/** Left column: comparison, search and filters, tree controls, history (collapsed) and the selection footer. */
export function ControlPanel({ collapsed, onToggle }: { collapsed: boolean; onToggle: () => void }) {
  const branch = useProjectStore((s) => s.info?.branch ?? s.gitStatus?.branch ?? null);
  const historyOpen = useGitTreeStore((s) => s.historyOpen);
  const setHistoryOpen = useGitTreeStore((s) => s.setHistoryOpen);
  const [open, setOpen] = useState({ comparison: true, filters: true, tree: true });
  const selectedPath = useGitTreeStore((s) => s.selected);

  if (collapsed) {
    return (
      <div className="flex h-full flex-col items-center gap-2 bg-bg py-2" aria-label="Git controls (collapsed)">
        <Button variant="ghost" size="icon" title="Show the controls" aria-label="Show the controls" onClick={onToggle}><PanelLeftOpen size={16} /></Button>
        <GitBranch size={15} className="text-muted" aria-hidden />
      </div>
    );
  }
  return (
    <aside className="flex h-full min-h-0 flex-col bg-bg" aria-label="Git controls">
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-border pl-4 pr-2">
        <div className="flex min-w-0 items-center gap-2">
          <h2 className="text-[13px] font-semibold">Git</h2>
          {branch && <span className="flex min-w-0 items-center gap-1 text-xs text-muted"><GitBranch size={12} className="shrink-0" /><span className="truncate">{branch}</span></span>}
        </div>
        <Button variant="ghost" size="icon" title="Collapse the controls" aria-label="Collapse the controls" onClick={onToggle}><PanelLeftClose size={16} /></Button>
      </header>
      <div className="scroll-y min-h-0 flex-1">
        <Section id="gt-comparison" title="Comparison" open={open.comparison} onToggle={() => setOpen((o) => ({ ...o, comparison: !o.comparison }))}><ComparisonSection /></Section>
        <Section id="gt-filters" title="Search and filters" open={open.filters} onToggle={() => setOpen((o) => ({ ...o, filters: !o.filters }))}><FilterSection /></Section>
        <Section id="gt-tree" title="Tree" open={open.tree} onToggle={() => setOpen((o) => ({ ...o, tree: !o.tree }))}><NavigationSection /></Section>
        <Section
          id="gt-history"
          title="History"
          open={historyOpen}
          onToggle={() => { const next = !historyOpen; setHistoryOpen(next); if (next) void useVersionsStore.getState().loadLog(); }}
        >
          <HistoryList />
        </Section>
        {selectedPath !== null && <div className="h-2" />}
      </div>
      <SelectionFooter />
    </aside>
  );
}
