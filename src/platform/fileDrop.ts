import { getCurrentWebview } from "@tauri-apps/api/webview";

export interface FileDropEvent {
  type: "enter" | "over" | "drop" | "leave";
  /** Absolute paths of the dragged files (empty for `over` and `leave`). */
  paths: string[];
  /** Pointer position in CSS pixels, relative to the window. */
  x: number;
  y: number;
}

/**
 * Files dragged from the operating system onto the window. The webview reports these itself (they never
 * reach HTML drag events), so this is separate from the in-app drag of tree entries.
 */
export async function listenFileDrop(callback: (event: FileDropEvent) => void): Promise<() => void> {
  const scale = () => window.devicePixelRatio || 1;
  return getCurrentWebview().onDragDropEvent((event) => {
    const p = event.payload;
    if (p.type === "leave") { callback({ type: "leave", paths: [], x: 0, y: 0 }); return; }
    callback({
      type: p.type,
      paths: "paths" in p ? p.paths : [],
      x: p.position.x / scale(),
      y: p.position.y / scale(),
    });
  });
}
