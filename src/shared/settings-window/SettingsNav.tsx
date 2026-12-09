import type { KeyboardEvent } from "react";
import { ChevronRight } from "lucide-react";
import type { SettingsPageDefinition } from "@/settings/registry";
import { settingsNavDomId } from "@/settings/registry";

export function SettingsNav({
  pages,
  activePageId,
  onSelect,
}: {
  pages: SettingsPageDefinition[];
  activePageId: string;
  onSelect: (pageId: string) => void;
}) {
  const categories = new Map<string, SettingsPageDefinition[]>();
  for (const page of pages) {
    const categoryPages = categories.get(page.category) ?? [];
    categoryPages.push(page);
    categories.set(page.category, categoryPages);
  }

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, pageId: string) => {
    const index = pages.findIndex((page) => page.id === pageId);
    let nextIndex: number | null = null;
    if (event.key === "ArrowDown") nextIndex = Math.min(pages.length - 1, index + 1);
    if (event.key === "ArrowUp") nextIndex = Math.max(0, index - 1);
    if (event.key === "Home") nextIndex = 0;
    if (event.key === "End") nextIndex = pages.length - 1;
    if (nextIndex !== null) {
      event.preventDefault();
      document.getElementById(settingsNavDomId(pages[nextIndex].id))?.focus();
    }
  };

  return (
    <nav aria-label="Settings navigation" className="scroll-y min-h-0 flex-1 px-2 pb-3">
      {[...categories.entries()].map(([category, categoryPages]) => (
        <div key={category} className="mb-4" role="group" aria-label={category}>
          <div className="flex items-center gap-1.5 px-2.5 pb-1.5 pt-2.5 text-[10px] font-semibold uppercase tracking-[0.12em] text-faint">
            <ChevronRight size={11} className="rotate-90" />
            {category}
          </div>
          {categoryPages.map((page) => {
            const active = page.id === activePageId;
            return (
              <button
                key={page.id}
                id={settingsNavDomId(page.id)}
                type="button"
                aria-current={active ? "page" : undefined}
                tabIndex={active ? 0 : -1}
                onClick={() => onSelect(page.id)}
                onKeyDown={(event) => handleKeyDown(event, page.id)}
                className={`relative flex h-8 w-full items-center rounded-input px-3 text-left text-[12px] transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent ${page.subcategory ? "ml-2 w-[calc(100%-8px)]" : ""} ${active ? "bg-soft font-medium text-fg" : "text-muted hover:bg-hover hover:text-fg"}`}
              >
                {active && <span className="absolute bottom-1.5 left-0 top-1.5 w-0.5 rounded-full bg-accent" />}
                <span className="truncate">{page.title}</span>
              </button>
            );
          })}
        </div>
      ))}
    </nav>
  );
}
