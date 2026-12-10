import type { SettingDefinition, SettingValue } from "@/settings/registry";
import { SettingRow } from "./SettingRow";

export function SettingsGroup({
  title,
  settings,
  values,
  onChange,
  onReset,
  highlightedId,
}: {
  title: string;
  settings: SettingDefinition[];
  values: Record<string, SettingValue>;
  onChange: (id: string, value: SettingValue) => void;
  onReset: (id: string) => void;
  highlightedId: string | null;
}) {
  // Rows already provide vertical padding; keep the gap between groups compact.
  return (
    <section className="mb-4" aria-label={title}>
      <h2 className="mb-1 border-b border-border pb-2 text-[10.5px] font-semibold uppercase tracking-[0.11em] text-muted">{title}</h2>
      <div>
        {settings.map((setting) => (
          <SettingRow
            key={setting.id}
            setting={setting}
            value={values[setting.id]}
            onChange={(value) => onChange(setting.id, value)}
            onReset={() => onReset(setting.id)}
            highlighted={highlightedId === setting.id}
          />
        ))}
      </div>
    </section>
  );
}
