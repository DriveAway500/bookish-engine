import { useState } from "react";
import { DndContext, PointerSensor, closestCenter, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { GripVertical, Plus } from "lucide-react";
import { useBookStore, useEditorStore } from "@/state";
import { useOpenFile, useUnversioned } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { StatusDot } from "@/shared/ui/misc";
import { FilePicker } from "@/shared/layout/FilePicker";
import { basename, dirname } from "@/lib/paths";
import { cn } from "@/lib/utils";

export function ReadingOrder() {
  const live = useBookStore((s) => s.readingOrder);
  const draft = useBookStore((s) => s.draftOrder);
  const order = draft ?? live;
  const [picker, setPicker] = useState(false);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

  const onDragEnd = (e: DragEndEvent) => {
    if (!e.over || e.active.id === e.over.id) return;
    useBookStore.getState().move(order.indexOf(String(e.active.id)), order.indexOf(String(e.over.id)));
  };

  return (
    <aside className="flex h-full min-w-0 flex-col bg-bg" aria-label="Reading order">
      <div className="flex h-12 shrink-0 items-center justify-between px-4">
        <h2 className="text-[13px] font-semibold">Reading order</h2>
        <Button variant="ghost" size="icon" aria-label="Add file" onClick={() => setPicker(true)}><Plus size={16} /></Button>
      </div>
      <div className="scroll-y min-h-0 flex-1 px-2.5 pb-3">
        <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
          <SortableContext items={order} strategy={verticalListSortingStrategy}>
            <ul>{order.map((p, i) => <Row key={p} path={p} index={i} reordering={draft !== null} />)}</ul>
          </SortableContext>
        </DndContext>
        {order.length === 0 && <p className="px-3 py-6 text-center text-muted">No files yet.</p>}
      </div>
      <div className="shrink-0 px-4 pb-4 pt-2 text-[11px] text-muted">
        <p>{order.length} file{order.length === 1 ? "" : "s"} in manuscript</p>
        <p className="mt-0.5 text-faint">Drag files to shape the reading order.</p>
      </div>
      <FilePicker open={picker} onOpenChange={setPicker} markdownOnly title="Add a file to the manuscript" exclude={order} onPick={(p) => useBookStore.getState().addFile(p)} />
    </aside>
  );
}

function Row({ path, index, reordering }: { path: string; index: number; reordering: boolean }) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: path });
  const doc = useBookStore((s) => s.docs[path]);
  const active = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path === path);
  const unversioned = useUnversioned().has(path);
  const openFile = useOpenFile();
  const section = dirname(path).split("/").pop()?.replace(/-/g, " ") || "project";
  return (
    <li ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition }} className={cn(isDragging && "relative z-10 opacity-80")}>
      <div
        {...attributes} {...listeners}
        onClick={() => !reordering && void openFile(path)}
        role="button"
        className={cn("group relative flex cursor-grab items-start gap-2 rounded-card px-2 py-2 transition-colors duration-150", active ? "bg-soft" : "hover:bg-hover", reordering && "ring-1 ring-border")}
      >
        {active && <span className="absolute inset-y-2 left-0 w-[3px] rounded-r bg-accent" />}
        <GripVertical size={12} className={cn("mt-1 shrink-0 text-faint", reordering ? "opacity-100" : "opacity-60")} />
        <span className="mt-0.5 w-5 shrink-0 font-mono text-[10px] text-faint">{String(index + 1).padStart(2, "0")}</span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5 text-[13px] font-semibold"><span className="truncate">{basename(path)}</span>{unversioned && <StatusDot tone="amber" />}</span>
          <span className="block truncate text-[11px] text-fg/80">{doc?.title ?? "…"}</span>
          <span className="block truncate text-[10.5px] text-muted">{section} · {doc?.words ?? 0} words</span>
        </span>
      </div>
    </li>
  );
}
