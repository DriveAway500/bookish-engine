import { RotateCcw } from "lucide-react";
import type { Ref } from "react";
import type { SettingDefinition, SettingValue } from "@/settings/registry";
import { SettingControl } from "./SettingsControls";

export function SettingRow({
  setting,
  value,
  onChange,
  onReset,
  highlighted,
  rowRef,
}: {
  setting: SettingDefinition;
  value: SettingValue;
  onChange: (value: SettingValue) => void;
  onReset: () => void;
  highlighted: boolean;
  rowRef?: Ref<HTMLDivElement>;
}) {
  const labelId = `setting-label-${setting.id}`;
  const dirty = !Object.is(value, setting.default);

  return (
    <div
      id={`setting-${setting.id}`}
      ref={rowRef}
      tabIndex={-1}
      className={`flex items-center gap-5 rounded-card px-2.5 py-3 transition-colors max-[560px]:flex-col max-[560px]:items-start max-[560px]:gap-2 ${highlighted ? "bg-soft outline outline-1 outline-accent" : "hover:bg-hover"} focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent`}
      data-setting-id={setting.id}
    >
      <div className="min-w-0 flex-1">
        <div id={labelId} className="text-[12.5px] font-medium text-fg">{setting.label}</div>
        {setting.description && <p className="mt-0.5 max-w-xl text-[11.5px] leading-relaxed text-muted">{setting.description}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2.5 max-[560px]:w-full max-[560px]:justify-between">
        <SettingControl setting={setting} value={value} onChange={onChange} labelId={labelId} />
        {dirty && (
          <button
            type="button"
            onClick={onReset}
            title={`Reset ${setting.label} to default`}
            aria-label={`Reset ${setting.label} to default`}
            className="flex h-7 w-7 items-center justify-center rounded-input text-faint transition-colors hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          >
            <RotateCcw size={13} />
          </button>
        )}
      </div>
    </div>
  );
}
