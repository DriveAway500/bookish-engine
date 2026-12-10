import { useEffect, useMemo, useRef, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import {
  buildSettingsPages,
  CUSTOM_SETTINGS_PAGES,
  searchSettingsAndPages,
  settingsPageId,
  settingsNavDomId,
  type SettingsSearchResult,
} from "@/settings/registry";
import { useSettings } from "@/settings/useSettings";
import { SettingsNav } from "./SettingsNav";
import { SettingsPage } from "./SettingsPage";
import { SettingsSearch } from "./SettingsSearch";
import { GitSettingsPage } from "./GitSettingsPage";

const PAGES = [...buildSettingsPages(), ...CUSTOM_SETTINGS_PAGES];

export function SettingsWindow({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [activePageId, setActivePageId] = useState(PAGES[0]?.id ?? "");
  const [query, setQuery] = useState("");
  const [highlightedId, setHighlightedId] = useState<string | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);
  const { values, set, reset, resetCategory } = useSettings();

  const activePage = PAGES.find((page) => page.id === activePageId) ?? PAGES[0];
  const results = useMemo(() => searchSettingsAndPages(query), [query]);

  useEffect(() => {
    if (!highlightedId || !open) return;
    // The target row belongs to the newly selected page, so wait for that page to render.
    const frame = window.requestAnimationFrame(() => {
      const row = document.getElementById(`setting-${highlightedId}`);
      row?.scrollIntoView({ behavior: "smooth", block: "center" });
      row?.focus({ preventScroll: true });
    });
    const timeout = window.setTimeout(() => setHighlightedId(null), 1500);
    return () => {
      window.cancelAnimationFrame(frame);
      window.clearTimeout(timeout);
    };
  }, [activePageId, highlightedId, open]);

  const selectSearchResult = (result: SettingsSearchResult) => {
    if (result.kind === "page") {
      setActivePageId(result.page.id);
      setQuery("");
      // The result button is unmounted when search closes; focus the selected navigation item.
      window.requestAnimationFrame(() => {
        document.getElementById(settingsNavDomId(result.page.id))?.focus();
      });
      return;
    }
    const setting = result.setting;
    setActivePageId(settingsPageId(setting.category, setting.subcategory));
    setQuery("");
    setHighlightedId(setting.id);
  };

  const handleEscape = (event: KeyboardEvent) => {
    if (query.trim()) {
      event.preventDefault();
      setQuery("");
      window.requestAnimationFrame(() => {
        document.getElementById(settingsNavDomId(activePageId))?.focus();
      });
    }
  };

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay style={{ backgroundColor: "color-mix(in srgb, var(--fg) 14%, transparent)" }} className="fixed inset-0 z-[100] animate-fade" />
        <Dialog.Content
          onOpenAutoFocus={(event) => {
            restoreFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
            event.preventDefault();
            searchInputRef.current?.focus();
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            restoreFocusRef.current?.focus();
          }}
          onEscapeKeyDown={handleEscape}
          className="fixed left-1/2 top-1/2 z-[101] flex h-[min(680px,calc(100vh-32px))] w-[min(920px,calc(100vw-32px))] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-card border border-border bg-card shadow-[0_24px_72px_color-mix(in_srgb,var(--fg)_18%,transparent)] outline-none max-[560px]:h-[calc(100vh-20px)] max-[560px]:w-[calc(100vw-16px)]"
          aria-describedby="settings-window-description"
        >
          <header className="flex h-12 shrink-0 items-center justify-between border-b border-border px-4">
            <div className="flex min-w-0 items-center gap-2.5">
              <Dialog.Title className="font-serif text-[15px] font-medium text-fg">Settings</Dialog.Title>
              <span className="h-3.5 w-px bg-border" />
              <Dialog.Description id="settings-window-description" className="truncate text-[11px] text-muted">MosaicPlus preferences</Dialog.Description>
            </div>
            <Dialog.Close asChild>
              <button
                type="button"
                aria-label="Close settings"
                className="flex h-7 w-7 items-center justify-center rounded-input text-muted transition-colors hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
              >
                <X size={15} />
              </button>
            </Dialog.Close>
          </header>

          <div className="flex min-h-0 flex-1">
            <aside className="flex w-[250px] max-w-[34%] shrink-0 flex-col border-r border-border bg-bg max-[560px]:w-[38%] max-[560px]:min-w-[112px]">
              <SettingsSearch
                query={query}
                onQueryChange={setQuery}
                results={results}
                inputRef={searchInputRef}
                onSelect={selectSearchResult}
              />
              {!query.trim() && (
                <SettingsNav pages={PAGES} activePageId={activePageId} onSelect={setActivePageId} />
              )}
            </aside>

            {activePage ? (
              activePage.custom === "git" ? (
                <GitSettingsPage />
              ) : (
                <SettingsPage
                  page={activePage}
                  values={values}
                  onChange={set}
                  onReset={reset}
                  onResetCategory={resetCategory}
                  highlightedId={highlightedId}
                />
              )
            ) : (
              <div className="flex flex-1 items-center justify-center text-sm text-muted">No settings are registered.</div>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
