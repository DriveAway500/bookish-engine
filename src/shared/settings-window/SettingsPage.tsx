import { RotateCcw } from "lucide-react";
import type { SettingsPageDefinition, SettingValue } from "@/settings/registry";
import { SettingsGroup } from "./SettingsGroup";

export function SettingsPage({
  page,
  values,
  onChange,
  onReset,
  onResetCategory,
  highlightedId,
}: {
  page: SettingsPageDefinition;
  values: Record<string, SettingValue>;
  onChange: (id: string, value: SettingValue) => void;
  onReset: (id: string) => void;
  onResetCategory: (category: string) => void;
  highlightedId: string | null;
}) {
  const groups = new Map<string, typeof page.settings>();
  for (const setting of page.settings) {
    const group = setting.group ?? "General";
    const current = groups.get(group) ?? [];
    current.push(setting);
    groups.set(group, current);
  }

  return (
    <main className="scroll-y min-w-0 flex-1 px-7 py-6 max-[560px]:px-4 max-[560px]:py-4" aria-label={`${page.title} settings`}>
      <header className="mb-7 flex items-start justify-between gap-4">
        <div className="min-w-0">
          <h1 className="font-serif text-[23px] font-medium leading-tight text-fg">{page.title}</h1>
          <p className="mt-1 text-xs text-muted">Configure {page.title.toLocaleLowerCase()} preferences in MosaicPlus.</p>
        </div>
        <button
          type="button"
          onClick={() => onResetCategory(page.category)}
          className="inline-flex shrink-0 items-center gap-1.5 rounded-input px-2 py-1.5 text-[11px] text-muted transition-colors hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          title={`Reset all ${page.category} settings`}
          aria-label={`Reset all ${page.category} settings`}
        >
          <RotateCcw size={12} />
          <span className="max-[560px]:sr-only">Reset category</span>
        </button>
      </header>

      {[...groups.entries()].map(([title, settings]) => (
        <SettingsGroup
          key={title}
          title={title}
          settings={settings}
          values={values}
          onChange={onChange}
          onReset={onReset}
          highlightedId={highlightedId}
        />
      ))}
    </main>
  );
}
