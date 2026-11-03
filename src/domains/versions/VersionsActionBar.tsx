import { ArrowDown, ArrowUp, CheckCheck, ChevronDown, Filter, Plus, Search } from "lucide-react";
import { useVersionsStore } from "@/state";
import { useSync } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";
import { Spinner, StatusDot } from "@/shared/ui/misc";

export function VersionsActionBar() {
  const sync = useSync();
  const query = useVersionsStore((s) => s.filters.query);
  const filterPath = useVersionsStore((s) => s.filters.path);
  const label = sync.state === "synced" ? "Synchronized" : sync.state === "ahead" ? `${sync.unpushed} ahead` : "Conflicts";
  return (
    <div className="flex h-12 shrink-0 items-center gap-3 border-t border-border bg-bg px-4">
      <Button variant="primary" onClick={() => useVersionsStore.getState().setCreateOpen(true)}><Plus size={15} /> Create version</Button>
      <span className="h-5 w-px bg-border" />
      <span className="flex items-center gap-1.5 text-xs text-muted">
        {sync.state === "synced" ? <CheckCheck size={14} /> : <StatusDot tone={sync.state === "conflict" ? "red" : "amber"} />} {label}
      </span>
      <Button size="sm" disabled={sync.busy.push || sync.unpushed === 0} onClick={() => void sync.send()}>{sync.busy.push ? <Spinner /> : <ArrowUp size={13} />} Send</Button>
      <Button size="sm" disabled={sync.busy.pull} onClick={() => void sync.receive()}>{sync.busy.pull ? <Spinner /> : <ArrowDown size={13} />} Receive</Button>
      <Menu>
        <MenuTrigger asChild><Button size="sm" variant="ghost"><Filter size={13} /> Filters <ChevronDown size={12} /></Button></MenuTrigger>
        <MenuContent>
          <MenuItem disabled={!filterPath} onSelect={() => void useVersionsStore.getState().setFilters({ path: null })}>All files</MenuItem>
          <MenuItem onSelect={() => void useVersionsStore.getState().loadLog({ reset: true })}>Reload history</MenuItem>
        </MenuContent>
      </Menu>
      <div className="relative ml-1 flex-1">
        <Search size={13} className="absolute left-2.5 top-[9px] text-faint" />
        <input
          value={query} onChange={(e) => void useVersionsStore.getState().setFilters({ query: e.target.value })}
          placeholder="Search commits..." aria-label="Search commits"
          className="h-8 w-full rounded-input border border-border bg-card pl-8 pr-2 text-[13px] outline-none focus:border-accent"
        />
      </div>
    </div>
  );
}
