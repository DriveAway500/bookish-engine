import { useUiConfigStore } from "@/state";
import { SETTINGS_REGISTRY, type SettingValue } from "./registry";

function findSetting(id: string) {
  const setting = SETTINGS_REGISTRY.find((entry) => entry.id === id);
  if (!setting) throw new Error(`Unknown setting: ${id}`);
  return setting;
}

export const settingsService = {
  get(id: string): SettingValue {
    return findSetting(id).get();
  },

  set(id: string, value: SettingValue): void {
    const setting = findSetting(id);
    if ((setting.type === "boolean" && typeof value !== "boolean") ||
      ((setting.type === "number" || setting.type === "slider") && (typeof value !== "number" || !Number.isFinite(value))) ||
      ((setting.type === "select" || setting.type === "segmented") && !setting.options?.some((option) => option.value === value))) {
      throw new TypeError(`Invalid value for setting: ${id}`);
    }
    setting.set(value);
  },

  reset(id: string): void {
    const setting = findSetting(id);
    setting.set(setting.default);
  },

  resetCategory(category: string): void {
    for (const setting of SETTINGS_REGISTRY) {
      if (setting.category === category) setting.set(setting.default);
    }
  },

  subscribe(listener: () => void): () => void {
    return useUiConfigStore.subscribe(() => listener());
  },

  /** A stable primitive snapshot for useSyncExternalStore. */
  getSnapshot(): string {
    return JSON.stringify(SETTINGS_REGISTRY.map((setting) => [setting.id, setting.get()]));
  },
};
