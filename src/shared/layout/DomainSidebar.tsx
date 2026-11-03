import { BookOpen, GitBranch, LayoutGrid, type LucideIcon } from "lucide-react";
import { useUiConfigStore, type Domain } from "@/state";
import { MosaicLogo } from "@/shared/ui/misc";
import { cn } from "@/lib/utils";

const ITEMS: { id: Domain; label: string; icon: LucideIcon }[] = [
  { id: "versions", label: "Versions", icon: GitBranch },
  { id: "structure", label: "Structure", icon: LayoutGrid },
  { id: "book", label: "Book", icon: BookOpen },
];

/** Layer 0 — fixed domain rail. No status indicators here. */
export function DomainSidebar() {
  const domain = useUiConfigStore((s) => s.domain);
  const setDomain = useUiConfigStore((s) => s.setDomain);
  return (
    <nav aria-label="Domains" className="flex w-[76px] shrink-0 flex-col items-stretch border-r border-border bg-rail">
      <div className="flex h-[60px] items-center justify-center"><MosaicLogo size={28} /></div>
      <div className="flex flex-col gap-1 px-2">
        {ITEMS.map(({ id, label, icon: Icon }) => {
          const active = domain === id;
          return (
            <button
              key={id}
              onClick={() => setDomain(id)}
              aria-current={active ? "page" : undefined}
              className={cn(
                "relative flex h-[58px] flex-col items-center justify-center gap-1 rounded-card text-[11px] transition-colors duration-150",
                active ? "bg-soft font-medium text-accent" : "text-muted hover:bg-hover hover:text-fg",
              )}
            >
              {active && <span className="absolute -left-2 top-3 h-8 w-[3px] rounded-r bg-accent" />}
              <Icon size={19} strokeWidth={1.6} />
              {label}
            </button>
          );
        })}
      </div>
    </nav>
  );
}
