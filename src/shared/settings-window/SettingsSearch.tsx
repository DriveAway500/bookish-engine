import { Search, X } from "lucide-react";
import type { RefObject } from "react";
import type { SettingDefinition } from "@/settings/registry";

export function SettingsSearch({
  query,
  onQueryChange,
  results,
  inputRef,
  onSelect,
}: {
  query: string;
  onQueryChange: (query: string) => void;
  results: SettingDefinition[];
  inputRef: RefObject<HTMLInputElement>;
  onSelect: (setting: SettingDefinition) => void;
}) {
  const searching = query.trim().length > 0;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="relative px-3 pb-3 pt-3">
        <Search size={14} className="pointer-events-none absolute left-5 top-[22px] text-faint" />
        <input
          ref={inputRef}
          type="search"
          role="searchbox"
          aria-label="Search all settings"
          aria-controls="settings-search-results"
          placeholder="Search settings"
          value={query}
          onChange={(event) => onQueryChange(event.currentTarget.value)}
          className="h-9 w-full rounded-input border border-border bg-field pl-8 pr-8 text-[12px] text-fg outline-none placeholder:text-faint focus:border-accent"
        />
        {searching && (
          <button
            type="button"
            onClick={() => onQueryChange("")}
            aria-label="Clear settings search"
            className="absolute right-5 top-[21px] flex h-5 w-5 items-center justify-center rounded text-faint hover:bg-hover hover:text-fg"
          >
            <X size={12} />
          </button>
        )}
      </div>

      {searching && (
        <div id="settings-search-results" className="scroll-y min-h-0 flex-1 px-2 pb-3" role="region" aria-label="Settings search results">
          {results.length > 0 ? results.map((setting) => (
            <button
              key={setting.id}
              type="button"
              onClick={() => onSelect(setting)}
              className="mb-1 flex w-full flex-col items-start rounded-card px-2.5 py-2 text-left transition-colors hover:bg-hover focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
            >
              <span className="text-[12px] font-medium text-fg">{setting.label}</span>
              <span className="mt-0.5 text-[10.5px] text-muted">{setting.category}{setting.subcategory ? ` › ${setting.subcategory}` : ""}</span>
              {setting.description && <span className="mt-1 line-clamp-2 text-[10.5px] leading-snug text-faint">{setting.description}</span>}
            </button>
          )) : (
            <div className="px-3 py-8 text-center">
              <p className="text-xs font-medium text-muted">No settings found</p>
              <p className="mt-1 text-[11px] text-faint">Try a different term or keyword.</p>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
