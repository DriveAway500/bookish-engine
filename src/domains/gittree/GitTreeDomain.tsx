import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle, type ImperativePanelHandle } from "react-resizable-panels";
import { useGitTreeStore, useProjectStore, useVersionsStore } from "@/state";
import { usePanelSizes } from "@/hooks";
import { CreateVersionModal } from "@/domains/versions/CreateVersionModal";
import { CanvasArea, HeaderStrip } from "./CanvasArea";
import { ControlPanel } from "./ControlPanel";
import { TreeViewProvider, useBuildTreeView } from "./useTreeView";

/** The Git page: a control panel on the left and the Git Tree canvas filling the rest. Diffs open in the editor. */
export function GitTreeDomain() {
  const { initial, onLayout } = usePanelSizes("gittree", [24, 76]);
  const panel = useRef<ImperativePanelHandle>(null);
  const [collapsed, setCollapsed] = useState(false);
  const view = useBuildTreeView();
  const wrap = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  // The control panel is 240–420 px wide whatever the size of the page (the editor may take half of it).
  useLayoutEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);
  const pct = (px: number) => (width > 0 ? Math.min(60, (px / width) * 100) : 24);
  const minSize = pct(240), maxSize = Math.max(pct(420), minSize + 5);
  const startSize = Math.min(maxSize, Math.max(minSize, initial[0]));
  const path = useProjectStore((s) => s.info?.path);

  // Entering the page: history, branches and tags are cheap to refresh; the tree only when something changed.
  useEffect(() => {
    if (!path) return;
    void useVersionsStore.getState().loadLog({ reset: true });
    void useGitTreeStore.getState().loadRefs().then(() => useGitTreeStore.getState().ensureFresh());
  }, [path]);

  const toggle = () => { const p = panel.current; if (p) (p.isCollapsed() ? p.expand() : p.collapse()); };

  return (
    <TreeViewProvider value={view}>
      <div
        ref={wrap}
        className="h-full"
        onKeyDownCapture={(e) => {
          // Ctrl/Cmd+F belongs to the tree search while this page has focus; elsewhere the global search keeps it.
          if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
            e.preventDefault();
            e.stopPropagation();
            if (collapsed) panel.current?.expand();
            requestAnimationFrame(() => { view.search.current?.focus(); view.search.current?.select(); });
          }
        }}
      >
        {width > 0 && <PanelGroup direction="horizontal" onLayout={onLayout}>
          <Panel
            ref={panel}
            defaultSize={startSize}
            minSize={minSize}
            maxSize={maxSize}
            collapsible
            collapsedSize={4}
            onCollapse={() => setCollapsed(true)}
            onExpand={() => setCollapsed(false)}
            className="border-r border-border"
          >
            <ControlPanel collapsed={collapsed} onToggle={toggle} />
          </Panel>
          <PanelResizeHandle className="resize-handle" />
          <Panel defaultSize={100 - startSize} minSize={35}>
            <div className="flex h-full min-w-0 flex-col bg-canvas">
              <HeaderStrip />
              <CanvasArea />
            </div>
          </Panel>
        </PanelGroup>}
        <CreateVersionModal />
      </div>
    </TreeViewProvider>
  );
}
