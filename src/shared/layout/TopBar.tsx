import { useState } from "react";
import { ChevronDown, MoreHorizontal, RefreshCw, SlidersHorizontal } from "lucide-react";
import { useProjectStore, useUiConfigStore } from "@/state";
import { useFileOps, useProjectPicker, useSync } from "@/hooks";
import { Menu, MenuContent, MenuItem, MenuLabel, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { Avatar, Kbd, StatusDot } from "@/shared/ui/misc";
import { SearchPalette } from "@/shared/search/SearchPalette";
import { SettingsModal } from "@/shared/settings/SettingsModal";
import { CloneDialog } from "./CloneDialog";

const SHORTCUTS: [string, string][] = [
  ["Focus search", "⌘ K"], ["Close tab", "Middle-click"], ["Create piece on canvas", "Double-click"],
  ["Multi-select pieces", "⌘ / Ctrl + click"], ["Compare two versions", "⌘ / Ctrl + click"], ["Zoom canvas", "Ctrl + wheel"],
];

const iconBtn = "flex h-8 w-8 items-center justify-center rounded-card text-muted transition-colors hover:bg-hover hover:text-fg data-[state=open]:bg-hover";

/** Layer 1 — project menu, search, utilities. */
export function TopBar() {
  const info = useProjectStore((s) => s.info);
  const author = useProjectStore((s) => s.author);
  const { openExisting, createNew, closeProject } = useProjectPicker();
  const sync = useSync();
  const ops = useFileOps();
  const [clone, setClone] = useState(false);
  const [settings, setSettings] = useState(false);
  const dot = sync.state === "conflict" ? "red" : ["ahead", "behind", "diverged", "no-remote"].includes(sync.state) ? "amber" : "green";

  return (
    <header className="flex h-12 shrink-0 items-center gap-4 border-b border-border bg-bg px-5">
      <Menu>
        <MenuTrigger className="flex items-center gap-1.5 rounded-card px-1.5 py-1 text-sm font-semibold hover:bg-hover data-[state=open]:bg-hover">
          {info?.name ?? "No project"} <ChevronDown size={14} className="text-muted" />
        </MenuTrigger>
        <MenuContent>
          <MenuItem onSelect={() => void openExisting()}>Open project…</MenuItem>
          <MenuItem onSelect={() => void createNew()}>Create project…</MenuItem>
          <MenuItem onSelect={() => setClone(true)}>Clone project…</MenuItem>
          <MenuSeparator />
          <MenuItem onSelect={() => void ops.revealOnDisk()}>Reveal in file manager</MenuItem>
          <MenuItem onSelect={() => void closeProject()}>Close project</MenuItem>
        </MenuContent>
      </Menu>

      <SearchPalette onOpenSettings={() => setSettings(true)} />

      <div className="flex items-center gap-1">
        <Menu>
          <MenuTrigger className={iconBtn} aria-label="Keyboard shortcuts"><SlidersHorizontal size={16} /></MenuTrigger>
          <MenuContent align="end" className="min-w-[260px]">
            <MenuLabel>Keyboard shortcuts</MenuLabel>
            {SHORTCUTS.map(([a, k]) => (
              <div key={a} className="flex items-center justify-between px-2 py-1.5 text-[13px]"><span>{a}</span><Kbd>{k}</Kbd></div>
            ))}
          </MenuContent>
        </Menu>

        <Menu>
          <MenuTrigger className={`${iconBtn} relative`} aria-label="Sync">
            <RefreshCw size={16} className={sync.busy.pull || sync.busy.push ? "animate-spin" : ""} />
            <StatusDot tone={dot} className="absolute right-1.5 top-1.5 ring-2 ring-bg" />
          </MenuTrigger>
          <MenuContent align="end">
            <MenuLabel>{sync.state === "conflict" ? "Conflicts to review" : sync.label}</MenuLabel>
            <MenuItem onSelect={() => void sync.send()} disabled={sync.busy.push || !sync.upstream || sync.ahead === 0}>Send versions</MenuItem>
            <MenuItem onSelect={() => void sync.receive()} disabled={sync.busy.pull || !sync.upstream}>Receive versions</MenuItem>
            <MenuSeparator />
            <MenuItem onSelect={() => void sync.reload()}>Reload project</MenuItem>
          </MenuContent>
        </Menu>

        <Menu>
          <MenuTrigger className="ml-1 rounded-full" aria-label="Account"><Avatar name={author?.name} size={26} /></MenuTrigger>
          <MenuContent align="end">
            <MenuLabel>{author ? `${author.name}` : "No author configured"}</MenuLabel>
            <MenuItem onSelect={() => setSettings(true)}>Settings…</MenuItem>
          </MenuContent>
        </Menu>

        <Menu>
          <MenuTrigger className={iconBtn} aria-label="More"><MoreHorizontal size={16} /></MenuTrigger>
          <MenuContent align="end">
            <MenuItem onSelect={() => setSettings(true)}>Settings…</MenuItem>
            <MenuItem onSelect={() => { const u = useUiConfigStore.getState(); u.setTheme(document.documentElement.classList.contains("dark") ? "light" : "dark"); }}>Toggle dark theme</MenuItem>
            <MenuSeparator />
            <MenuItem onSelect={() => void closeProject()}>Close project</MenuItem>
          </MenuContent>
        </Menu>
      </div>

      <CloneDialog open={clone} onOpenChange={setClone} />
      <SettingsModal open={settings} onOpenChange={setSettings} />
    </header>
  );
}
