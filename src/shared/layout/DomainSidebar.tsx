import type { ReactNode } from "react";
import { useProjectStore, useUiConfigStore, type Domain } from "@/state";
import { BookOpen, GitBranch, LayoutGrid, Settings, type LucideIcon } from "lucide-react";
import { Avatar, Kbd } from "@/shared/ui/misc";
import { Menu, MenuContent, MenuLabel, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { cn } from "@/lib/utils";

const ITEMS: { id: Domain; label: string; icon: LucideIcon }[] = [
  { id: "structure", label: "Structure", icon: LayoutGrid },
  { id: "versions", label: "Versions", icon: GitBranch },
  { id: "book", label: "Preview", icon: BookOpen },
];

const SHORTCUTS: [string, string][] = [
  ["Focus search", "⌘ K"],
  ["Open settings", "⌘ / Ctrl + ,"],
  ["Close tab", "Middle-click"],
  ["Create piece on canvas", "Double-click"],
  ["Multi-select pieces", "⌘ / Ctrl + click"],
  ["Compare two versions", "⌘ / Ctrl + click"],
  ["Zoom canvas", "Ctrl + wheel"],
];

const RAIL_BUTTON =
  "relative flex size-10 shrink-0 items-center justify-center rounded-card transition-colors duration-150";

/** Floating label shown beside an icon on hover / keyboard focus. */
function RailTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="group relative">
      {children}
      <span
        role="tooltip"
        className="pointer-events-none absolute left-full top-1/2 z-50 ml-2 -translate-y-1/2 whitespace-nowrap rounded-card border border-border bg-bg px-2 py-1 text-xs text-fg opacity-0 shadow-md transition-opacity duration-100 group-hover:opacity-100 group-has-[:focus-visible]:opacity-100 group-has-[[data-state=open]]:hidden"
      >
        {label}
      </span>
    </div>
  );
}

/** Activity Bar: icon-only domain navigation above, settings and profile anchored at the bottom. */
export function DomainSidebar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const domain = useUiConfigStore((s) => s.domain);
  const setDomain = useUiConfigStore((s) => s.setDomain);
  const author = useProjectStore((s) => s.author);

  return (
    <nav aria-label="Activity Bar" className="flex min-h-0 w-12 shrink-0 flex-col border-r border-border bg-rail">
      <div className="flex flex-1 flex-col gap-1 px-1 pt-1.5">
        {ITEMS.map(({ id, label, icon: Icon }) => {
          const active = domain === id;
          return (
            <RailTip key={id} label={label}>
              <button
                type="button"
                onClick={() => setDomain(id)}
                aria-current={active ? "page" : undefined}
                aria-label={label}
                className={cn(RAIL_BUTTON, active ? "bg-soft text-accent" : "text-muted hover:bg-hover hover:text-fg")}
              >
                {active && <span className="absolute -left-1 top-2 h-6 w-[2px] rounded-r bg-accent" />}
                <Icon size={20} strokeWidth={1.6} />
              </button>
            </RailTip>
          );
        })}
      </div>

      <div className="flex shrink-0 flex-col gap-1 px-1 py-1.5">
        <RailTip label="Settings">
          <button
            type="button"
            onClick={onOpenSettings}
            className={cn(RAIL_BUTTON, "text-muted hover:bg-hover hover:text-fg")}
            aria-label="Settings"
          >
            <Settings size={20} strokeWidth={1.6} />
          </button>
        </RailTip>

        <Menu>
          <RailTip label={author?.name ? `Profile · ${author.name}` : "Profile"}>
            <MenuTrigger
              className={cn(RAIL_BUTTON, "text-muted hover:bg-hover hover:text-fg data-[state=open]:bg-hover")}
              aria-label="Profile"
            >
              <Avatar name={author?.name} size={22} />
            </MenuTrigger>
          </RailTip>
          <MenuContent side="top" align="start" className="min-w-[280px]">
            <MenuLabel>{author ? author.name : "No author configured"}</MenuLabel>
            <MenuSeparator />
            <MenuLabel>Keyboard shortcuts</MenuLabel>
            {SHORTCUTS.map(([action, shortcut]) => (
              <div key={action} className="flex items-center justify-between gap-4 px-2 py-1.5 text-[13px]">
                <span>{action}</span>
                <Kbd>{shortcut}</Kbd>
              </div>
            ))}
          </MenuContent>
        </Menu>
      </div>
    </nav>
  );
}