import { useEffect, useState, type KeyboardEvent } from "react";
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
  const [collapsedCategories, setCollapsedCategories] = useState<Set<string>>(() => new Set());
  const categories = new Map<string, SettingsPageDefinition[]>();
  for (const page of pages) {
    const categoryPages = categories.get(page.category) ?? [];
    categoryPages.push(page);
    categories.set(page.category, categoryPages);
  }

  useEffect(() => {
    const activePage = pages.find((page) => page.id === activePageId);
    if (!activePage) return;
    setCollapsedCategories((current) => {
      if (!current.has(activePage.category)) return current;
      const next = new Set(current);
      next.delete(activePage.category);
      return next;
    });
  }, [activePageId, pages]);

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
          <button
            type="button"
            aria-expanded={!collapsedCategories.has(category)}
            aria-controls={`settings-category-${category.replace(/[^a-zA-Z0-9_-]/g, "-")}`}
            onClick={() => setCollapsedCategories((current) => {
              const next = new Set(current);
              if (next.has(category)) next.delete(category);
              else next.add(category);
              return next;
            })}
            className="flex w-full items-center gap-1.5 px-2.5 pb-1.5 pt-2.5 text-left text-[10px] font-semibold uppercase tracking-[0.12em] text-faint hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          >
            <ChevronRight size={11} className={collapsedCategories.has(category) ? "" : "rotate-90"} />
            {category}
          </button>
          <div id={`settings-category-${category.replace(/[^a-zA-Z0-9_-]/g, "-")}`} hidden={collapsedCategories.has(category)}>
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
        </div>
      ))}
    </nav>
  );
}
