import type { ComponentType, KeyboardEvent, ReactNode } from "react";
import type { SettingDefinition, SettingType, SettingValue } from "@/settings/registry";

export interface SettingControlProps {
  setting: SettingDefinition;
  value: SettingValue;
  onChange: (value: SettingValue) => void;
  labelId: string;
}

function BooleanControl({ value, onChange, labelId }: SettingControlProps) {
  const checked = Boolean(value);
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-labelledby={labelId}
      onClick={() => onChange(!checked)}
      className={`relative h-5 w-9 shrink-0 rounded-full border transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent ${checked ? "border-accent bg-accent" : "border-border bg-field"}`}
    >
      <span className={`absolute top-0.5 h-3.5 w-3.5 rounded-full bg-card shadow-sm transition-transform ${checked ? "translate-x-[17px]" : "translate-x-0.5"}`} />
    </button>
  );
}

function NumberControl({ setting, value, onChange, labelId }: SettingControlProps) {
  const numericValue = typeof value === "number" ? value : Number(value ?? 0);
  return (
    <input
      type="number"
      aria-labelledby={labelId}
      min={setting.min}
      max={setting.max}
      step={setting.step ?? 1}
      value={Number.isFinite(numericValue) ? numericValue : 0}
      onChange={(event) => onChange(event.currentTarget.value === "" ? 0 : Number(event.currentTarget.value))}
      className="h-8 w-24 rounded-input border border-border bg-field px-2 text-right text-[12px] text-fg outline-none focus:border-accent"
    />
  );
}

function SliderControl({ setting, value, onChange, labelId }: SettingControlProps) {
  const min = setting.min ?? 0;
  const max = setting.max ?? 100;
  const numericValue = typeof value === "number" ? value : Number(value ?? min);
  const displayValue = Number.isFinite(numericValue) ? numericValue : min;
  return (
    <div className="flex w-44 items-center gap-3 max-[560px]:w-full">
      <input
        type="range"
        aria-labelledby={labelId}
        min={min}
        max={max}
        step={setting.step ?? 1}
        value={displayValue}
        onChange={(event) => onChange(Number(event.currentTarget.value))}
        className="h-1.5 min-w-0 flex-1 cursor-pointer accent-accent"
      />
      <span className="w-9 text-right text-xs tabular-nums text-muted">{displayValue}</span>
    </div>
  );
}

function SelectControl({ setting, value, onChange, labelId }: SettingControlProps) {
  return (
    <select
      aria-labelledby={labelId}
      value={String(value ?? "")}
      onChange={(event) => {
        const selected = setting.options?.find((option) => String(option.value) === event.currentTarget.value);
        if (selected) onChange(selected.value);
      }}
      className="h-8 min-w-36 max-w-52 rounded-input border border-border bg-field px-2.5 text-[12px] text-fg outline-none focus:border-accent max-[560px]:w-full max-[560px]:max-w-none"
    >
      {(setting.options ?? []).map((option) => (
        <option key={String(option.value)} value={String(option.value)}>{option.label}</option>
      ))}
    </select>
  );
}

function SegmentedControl({ setting, value, onChange, labelId }: SettingControlProps) {
  const options = setting.options ?? [];
  const selectedIndex = options.findIndex((option) => option.value === value);
  // Keep one radio tabbable even if a persisted value no longer matches an option.
  const activeIndex = selectedIndex >= 0 ? selectedIndex : 0;

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    let nextIndex: number | null = null;

    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      nextIndex = (index + 1) % options.length;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      nextIndex = (index - 1 + options.length) % options.length;
    } else if (event.key === "Home") {
      nextIndex = 0;
    } else if (event.key === "End") {
      nextIndex = options.length - 1;
    }

    if (nextIndex !== null && options.length > 0) {
      event.preventDefault();
      onChange(options[nextIndex].value);
      event.currentTarget.parentElement
        ?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[nextIndex]
        ?.focus();
    }
  };

  return (
    <div role="radiogroup" aria-labelledby={labelId} className="inline-flex rounded-input border border-border bg-field p-0.5">
      {options.map((option, index) => {
        const selected = option.value === value;
        return (
          <button
            key={String(option.value)}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={index === activeIndex ? 0 : -1}
            onKeyDown={(event) => handleKeyDown(event, index)}
            onClick={() => onChange(option.value)}
            className={`rounded-[3px] px-2.5 py-1 text-[11px] transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent ${selected ? "bg-card text-fg shadow-sm" : "text-muted hover:text-fg"}`}
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}

function ColorControl({ setting, value, onChange, labelId }: SettingControlProps) {
  return (
    <input
      type="color"
      aria-labelledby={labelId}
      value={typeof value === "string" ? value : String(setting.default)}
      onChange={(event) => onChange(event.currentTarget.value)}
      className="h-8 w-12 cursor-pointer rounded-input border border-border bg-field p-1"
    />
  );
}

function PathControl({ value, onChange, labelId }: SettingControlProps) {
  return (
    <input
      type="text"
      aria-labelledby={labelId}
      value={typeof value === "string" ? value : ""}
      onChange={(event) => onChange(event.currentTarget.value)}
      className="h-8 w-56 max-w-full rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent"
    />
  );
}

function CustomControl({ setting, value, onChange }: SettingControlProps) {
  const render = setting.customControl;
  const content: ReactNode = render ? render(value, onChange) : null;
  return <>{content}</>;
}

const CONTROL_BY_TYPE: Record<SettingType, ComponentType<SettingControlProps>> = {
  boolean: BooleanControl,
  number: NumberControl,
  slider: SliderControl,
  select: SelectControl,
  segmented: SegmentedControl,
  color: ColorControl,
  path: PathControl,
  custom: CustomControl,
};

export function SettingControl(props: SettingControlProps) {
  const Control = CONTROL_BY_TYPE[props.setting.type];
  return <Control {...props} />;
}
