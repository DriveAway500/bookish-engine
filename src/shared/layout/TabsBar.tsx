import { useEffect, useRef, useState } from "react";
import { DndContext, PointerSensor, closestCenter, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, horizontalListSortingStrategy, useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { FileText, GitBranch, GitCommitHorizontal, GitCompare, Image as ImageIcon, MoreHorizontal, Pin, Plus, X } from "lucide-react";
import { isImage } from "@/lib/paths";
import { useEditorStore, type Tab } from "@/state";
import { useFileOps, useOpenFile, useUnversioned } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { StatusDot } from "@/shared/ui/misc";
import { FilePicker } from "./FilePicker";
import { cn } from "@/lib/utils";

/** Layer 2 — never collapses: shows "No file open" + "+" when empty. */
export function TabsBar() {
  const tabs = useEditorStore((s) => s.tabs);
  const activeId = useEditorStore((s) => s.activeTabId);
  const openFile = useOpenFile();
  const [picker, setPicker] = useState(false);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));
  const strip = useRef<HTMLDivElement>(null);

  // Keep the active tab visible. Only the strip scrolls: scrollIntoView would also move ancestors.
  useEffect(() => {
    const box = strip.current;
    const tab = box?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
    if (!box || !tab) return;
    const bounds = box.getBoundingClientRect();
    const rect = tab.getBoundingClientRect();
    if (rect.left < bounds.left) box.scrollLeft -= bounds.left - rect.left;
    else if (rect.right > bounds.right) box.scrollLeft += rect.right - bounds.right;
  }, [activeId, tabs]);

  const onDragEnd = (e: DragEndEvent) => {
    if (e.over && e.active.id !== e.over.id) useEditorStore.getState().reorder(String(e.active.id), String(e.over.id));
  };

  return (
    <div className="flex h-[38px] shrink-0 items-stretch border-b border-border bg-rail" role="tablist" aria-label="Open files">
      {tabs.length === 0 && <span className="flex items-center px-4 text-xs text-faint">No file open</span>}
      <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
        <SortableContext items={tabs.map((t) => t.id)} strategy={horizontalListSortingStrategy}>
          <div
            ref={strip}
            // A visible scrollbar would squeeze the tabs, so the mouse wheel scrolls the strip instead.
            onWheel={(e) => { if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) e.currentTarget.scrollLeft += e.deltaY; }}
            className="flex min-w-0 items-stretch overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          >
            {tabs.map((t) => <TabItem key={t.id} tab={t} active={t.id === activeId} />)}
          </div>
        </SortableContext>
      </DndContext>
      <button onClick={() => setPicker(true)} className="flex w-10 items-center justify-center text-muted hover:bg-hover hover:text-fg" aria-label="Open a file">
        <Plus size={16} />
      </button>
      <FilePicker open={picker} onOpenChange={setPicker} onPick={(p) => void openFile(p)} />
    </div>
  );
}

function TabItem({ tab, active }: { tab: Tab; active: boolean }) {
  const { attributes, listeners, setNodeRef, transform, transition } = useSortable({ id: tab.id });
  const save = useEditorStore((s) => s.saveState[tab.id]);
  const unversioned = useUnversioned().has(tab.path) && tab.kind === "current";
  const ops = useFileOps();
  const st = useEditorStore.getState;
  // Git tabs have a synthetic path; a diff points at its file, a commit at nothing.
  const revealPath = tab.kind === "diff" ? tab.git?.path ?? null : tab.kind === "commit" ? null : tab.currentPath ?? tab.path;
  const autosavePending = save === "pending" || save === "saving";

  const actions: { label: string; run: () => void; danger?: boolean; sep?: boolean }[] = [
    { label: "Close", run: () => void st().close(tab.id) },
    { label: "Close others", run: () => void st().closeOthers(tab.id) },
    { label: "Close all", run: () => void st().closeAll() },
    { label: tab.pinned ? "Unpin" : "Pin", run: () => st().togglePin(tab.id), sep: true },
    ...(revealPath ? [
      { label: "Reveal in folder tree", run: () => void ops.revealOnCanvas(revealPath) },
      { label: "Reveal on canvas", run: () => void ops.revealOnCanvas(revealPath) },
    ] : []),
  ];

  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div
          ref={setNodeRef}
          style={{ transform: CSS.Transform.toString(transform), transition }}
          onMouseDown={(e) => { if (e.button === 1) { e.preventDefault(); void st().close(tab.id); } }}
          className={cn(
            "group relative flex min-w-[140px] max-w-[220px] shrink-0 items-center gap-2 border-r border-border pl-3 pr-1.5 text-[13px]",
            active ? "bg-bg text-fg" : "text-muted hover:bg-hover",
          )}
          {...attributes}
          {...listeners}
          role="tab"
          aria-selected={active}
          onClick={() => st().activate(tab.id)}
        >
          {tab.kind === "parallel" ? <GitBranch size={14} className="shrink-0 text-amber" /> : tab.kind === "diff" ? <GitCompare size={14} className="shrink-0 text-info" /> : tab.kind === "commit" ? <GitCommitHorizontal size={14} className="shrink-0 text-info" /> : isImage(tab.path) ? <ImageIcon size={14} className="shrink-0" /> : <FileText size={14} className="shrink-0" />}
          <span className="truncate">{tab.label}</span>
          {tab.pinned && <Pin size={11} className="shrink-0 text-faint" />}
          <span className="ml-auto flex shrink-0 items-center gap-1">
            {unversioned && <StatusDot tone="amber" title="Changes not yet in a version" />}
            {autosavePending && <StatusDot tone="blue" title="Saving…" />}
            <Menu>
              <MenuTrigger asChild>
                <button onClick={(e) => e.stopPropagation()} onPointerDown={(e) => e.stopPropagation()} className="rounded p-0.5 text-faint opacity-0 hover:bg-hover hover:text-fg group-hover:opacity-100 data-[state=open]:opacity-100" aria-label="Tab actions">
                  <MoreHorizontal size={13} />
                </button>
              </MenuTrigger>
              <MenuContent>
                {actions.map((a) => (<div key={a.label}>{a.sep && <MenuSeparator />}<MenuItem onSelect={a.run}>{a.label}</MenuItem></div>))}
              </MenuContent>
            </Menu>
            <button
              onClick={(e) => { e.stopPropagation(); void st().close(tab.id); }}
              onPointerDown={(e) => e.stopPropagation()}
              className="rounded p-0.5 text-muted hover:bg-hover hover:text-fg"
              aria-label={`Close ${tab.label}`}
            >
              <X size={14} />
            </button>
          </span>
          {active && <span className="absolute inset-x-0 bottom-0 h-[2px] bg-accent" />}
        </div>
      </ContextTrigger>
      <ContextContent>
        {actions.map((a) => (<div key={a.label}>{a.sep && <ContextSeparator />}<ContextItem onSelect={a.run}>{a.label}</ContextItem></div>))}
      </ContextContent>
    </ContextMenu>
  );
}
