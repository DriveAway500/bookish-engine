import { useCallback, useState } from "react";
import { useUiConfigStore } from "@/state";

/** Persisted percentage layout for a `react-resizable-panels` group. */
export function usePanelSizes(key: string, fallback: number[]) {
  const [initial] = useState(() => {
    const saved = useUiConfigStore.getState().panelWidths[key];
    return saved && saved.length === fallback.length ? saved : fallback;
  });
  const onLayout = useCallback((sizes: number[]) => useUiConfigStore.getState().setPanelWidth(key, sizes), [key]);
  return { initial, onLayout };
}
