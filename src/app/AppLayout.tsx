import { useEffect, useRef, useState, type MouseEvent } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useEditorStore, useUiConfigStore } from "@/state";
import { DomainSidebar } from "@/shared/layout/DomainSidebar";
import { TopBar } from "@/shared/layout/TopBar";
import { TabsBar } from "@/shared/layout/TabsBar";
import { ErrorBanner } from "@/shared/layout/ErrorBanner";
import { ConflictModal } from "@/shared/layout/ConflictModal";
import { EditorPanel } from "@/shared/editor/EditorPanel";
import { SettingsWindow } from "@/shared/settings-window/SettingsWindow";
import { StructureDomain } from "@/domains/structure/StructureDomain";
import { VersionsDomain } from "@/domains/versions/VersionsDomain";
import { BookDomain } from "@/domains/book/BookDomain";

const MIN_EDITOR_PX = 300;

type WindowResizeDirection = "East" | "North" | "NorthEast" | "NorthWest" | "South" | "SouthEast" | "SouthWest" | "West";

const RESIZE_HANDLES: { direction: WindowResizeDirection; className: string }[] = [
  { direction: "North", className: "left-3 right-3 top-0 h-1 cursor-ns-resize" },
  { direction: "South", className: "bottom-0 left-3 right-3 h-1 cursor-ns-resize" },
  { direction: "West", className: "bottom-3 left-0 top-3 w-1 cursor-ew-resize" },
  { direction: "East", className: "bottom-3 right-0 top-3 w-1 cursor-ew-resize" },
  { direction: "NorthWest", className: "left-0 top-0 size-3 cursor-nwse-resize" },
  { direction: "NorthEast", className: "right-0 top-0 size-3 cursor-nesw-resize" },
  { direction: "SouthWest", className: "bottom-0 left-0 size-3 cursor-nesw-resize" },
  { direction: "SouthEast", className: "bottom-0 right-0 size-3 cursor-nwse-resize" },
];

/** Restore edge/corner resizing when native window decorations are disabled. */
function WindowResizeHandles() {
  if (!isTauri()) return null;

  const startResize = (direction: WindowResizeDirection, event: MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    void getCurrentWindow().startResizeDragging(direction).catch((error: unknown) => {
      console.error(`Could not resize the application window from ${direction}`, error);
    });
  };

  return (
    <div className="pointer-events-none fixed inset-0 z-[90]" aria-hidden="true">
      {RESIZE_HANDLES.map(({ direction, className }) => (
        <div
          key={direction}
          className={`pointer-events-auto absolute ${className}`}
          onMouseDown={(event) => startResize(direction, event)}
        />
      ))}
    </div>
  );
}

/** Persistent chrome (layers 0–2) + domain area (3) + global editor (4). Only layer 3 changes with the domain. */
export function AppLayout() {
  const domain = useUiConfigStore((s) => s.domain);
  const editorVisible = useUiConfigStore((s) => s.editorVisible);
  const maximized = useUiConfigStore((s) => s.editorMaximized);
  const editorWidth = useUiConfigStore((s) => s.editorWidth);
  const hasTab = useEditorStore((s) => s.activeTabId !== null);
  const editorOpen = editorVisible && hasTab;
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const host = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const el = host.current; if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth)); ro.observe(el); setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  const pct = (px: number) => (width ? Math.min(75, Math.max(15, (px / width) * 100)) : 30);
  const DomainView = { structure: StructureDomain, versions: VersionsDomain, book: BookDomain }[domain];

  return (
    <div className="flex h-full min-h-0 flex-col">
      <TopBar onOpenSettings={() => setSettingsOpen(true)} />
      <div className="flex min-h-0 flex-1">
        <DomainSidebar onOpenSettings={() => setSettingsOpen(true)} />
        <div className="flex min-w-0 flex-1 flex-col">
          <TabsBar />
          <ErrorBanner />
          <div ref={host} className="min-h-0 flex-1">
            {editorOpen && maximized ? (
              <EditorPanel />
            ) : (
              <PanelGroup direction="horizontal">
                <Panel id="domain" order={1} minSize={25}><DomainView /></Panel>
                {editorOpen && (
                  <>
                    <PanelResizeHandle className="resize-handle" />
                    <Panel
                      id="editor" order={2} defaultSize={pct(editorWidth)} minSize={pct(MIN_EDITOR_PX)} maxSize={70}
                      onResize={(size) => { if (width) useUiConfigStore.getState().setEditorWidth((size / 100) * width); }}
                    >
                      <EditorPanel />
                    </Panel>
                  </>
                )}
              </PanelGroup>
            )}
          </div>
        </div>
      </div>
      <SettingsWindow open={settingsOpen} onOpenChange={setSettingsOpen} />
      <WindowResizeHandles />
      <ConflictModal />
    </div>
  );
}
