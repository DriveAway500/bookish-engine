import { useMemo, useSyncExternalStore } from "react";
import { SETTINGS_REGISTRY, type SettingValue } from "./registry";
import { settingsService } from "./service";

export function useSettings() {
  const snapshot = useSyncExternalStore(
    settingsService.subscribe,
    settingsService.getSnapshot,
    settingsService.getSnapshot,
  );

  const values = useMemo(() => Object.fromEntries(
    SETTINGS_REGISTRY.map((setting) => [setting.id, setting.get()]),
  ) as Record<string, SettingValue>, [snapshot]);

  return {
    values,
    get: settingsService.get,
    set: settingsService.set,
    reset: settingsService.reset,
    resetCategory: settingsService.resetCategory,
  };
}
