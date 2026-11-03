import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, FileText, Folder, FolderOpen, LayoutGrid, Plus, Search } from "lucide-react";
import { useEditorStore, useProjectStore, useStructureStore, type DirEntryDto } from "@/state";
import { useFileOps, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";
import { Button } from "@/shared/ui/button";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Input, StatusDot } from "@/shared/ui/misc";
import { basename, dirname, isHidden } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { CANVAS_DRAG_MIME } from "./Canvas";

interface Node { name: string; path: string; dir: boolean; children: Node[] }

/** Builds a nested tree from the flat backend listing; folders are implied by their files. */
function buildTree(entries: DirEntryDto[]): Node[] {
  const root: Node = { name: "", path: "", dir: true, children: [] };
  const index = new Map<string, Node>([["", root]]);
  const ensureDir = (p: string): Node => {
    const hit = index.get(p);
    if (hit) return hit;
    const n: Node = { name: basename(p), path: p, dir: true, children: [] };
    index.set(p, n);
    ensureDir(dirname(p)).children.push(n);
    return n;
  };
  for (const e of entries) {
    if (isHidden(e.path) || e.path === "book.json") continue;
    if (e.kind === "Dir") ensureDir(e.path);
    else ensureDir(dirname(e.path)).children.push({ name: basename(e.path), path: e.path, dir: false, children: [] });
  }
  const sort = (n: Node) => { n.children.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1)); n.children.forEach(sort); };
  sort(root);
  return root.children;
}

/** Heuristic: canvas metadata files live inside the folder they describe. */
const hasCanvasMeta = (entries: DirEntryDto[], folder: string) =>
  entries.some((e) => (dirname(e.path) === folder && /canvas.*\.json$/i.test(basename(e.path))) || e.path.startsWith(`${folder}/.mosaic/`) && /canvas/i.test(e.path));

export function FolderTree() {
  const tree = useProjectStore((s) => s.tree);
  const selectedFolder = useStructureStore((s) => s.selectedFolder);
  const activePath = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path ?? null);
  const unversioned = useUnversioned();
  const selectFolder = useSelectFolder();
  const openFile = useOpenFile();
  const ops = useFileOps();
  const [filter, setFilter] = useState("");
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState<{ title: string; initial: string; submit: (v: string) => void } | null>(null);

  const nodes = useMemo(() => buildTree(tree), [tree]);
  const canvasFolders = useMemo(() => new Set(tree.filter((e) => e.kind === "Dir" || true).map((e) => dirname(e.path)).filter((f) => hasCanvasMeta(tree, f))), [tree]);
  const q = filter.trim().toLowerCase();

  const visible = (n: Node): boolean => !q || n.path.toLowerCase().includes(q) || n.children.some(visible);
  const toggle = (p: string) => setCollapsed((s) => { const x = new Set(s); if (x.has(p)) x.delete(p); else x.add(p); return x; });
  const target = selectedFolder ?? "";

  const rename = (n: Node) => setDialog({ title: `Rename ${n.name}`, initial: n.name, submit: (v) => void ops.rename(n.path, v) });

  const renderNode = (n: Node, depth: number) => {
    if (!visible(n)) return null;
    const open = q ? true : !collapsed.has(n.path);
    const isSel = n.dir && selectedFolder === n.path;
    const isActive = !n.dir && activePath === n.path;
    return (
      <li key={n.path}>
        <ContextMenu>
          <ContextTrigger asChild>
            <button
              draggable={!n.dir}
              onDragStart={(e) => { if (!n.dir) { e.dataTransfer.setData(CANVAS_DRAG_MIME, n.path); e.dataTransfer.effectAllowed = "copy"; } }}
              onClick={() => { if (n.dir) { void selectFolder(n.path); if (collapsed.has(n.path)) toggle(n.path); } else void openFile(n.path); }}
              style={{ paddingLeft: 10 + depth * 18 }}
              className={cn(
                "group flex h-[27px] w-full items-center gap-2 rounded-input pr-2 text-left text-[13px] transition-colors duration-150",
                isSel || isActive ? "bg-soft font-semibold text-accent" : "text-fg hover:bg-hover",
              )}
            >
              {n.dir ? (
                <span onClick={(e) => { e.stopPropagation(); toggle(n.path); }} className="flex text-muted" role="button" aria-label={open ? "Collapse" : "Expand"}>
                  {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                </span>
              ) : <span className="w-[13px]" />}
              {n.dir ? (open ? <FolderOpen size={14} className="shrink-0 text-muted" /> : <Folder size={14} className="shrink-0 text-muted" />) : <FileText size={14} className="shrink-0 text-muted" />}
              <span className="truncate">{n.name}</span>
              <span className="ml-auto flex items-center gap-1.5">
                {!n.dir && unversioned.has(n.path) && <StatusDot tone="amber" title="Changes not yet in a version" />}
                {n.dir && canvasFolders.has(n.path) && <LayoutGrid size={11} className="text-accent" aria-label="Has canvas" />}
              </span>
            </button>
          </ContextTrigger>
          <ContextContent>
            {!n.dir && <ContextItem onSelect={() => void openFile(n.path)}>Reveal in editor</ContextItem>}
            {!n.dir && <ContextItem onSelect={() => void ops.revealOnCanvas(n.path)}>Reveal on canvas</ContextItem>}
            {n.dir && <ContextItem onSelect={() => setDialog({ title: "New file", initial: "untitled.md", submit: (v) => void ops.newFile(n.path, v) })}>New file here</ContextItem>}
            <ContextItem onSelect={() => rename(n)}>Rename…</ContextItem>
            <ContextItem onSelect={() => setDialog({ title: `Move ${n.name}`, initial: n.path, submit: (v) => void ops.move(n.path, v) })}>Move…</ContextItem>
            <ContextSeparator />
            <ContextItem danger onSelect={() => void ops.remove(n.path)}>Delete</ContextItem>
          </ContextContent>
        </ContextMenu>
        {n.dir && open && n.children.length > 0 && <ul>{n.children.map((c) => renderNode(c, depth + 1))}</ul>}
      </li>
    );
  };

  return (
    <aside className="flex h-full min-w-0 flex-col bg-bg" aria-label="Folders and files">
      <div className="flex h-12 shrink-0 items-center justify-between px-4">
        <h2 className="text-[13px] font-semibold">Folders &amp; files</h2>
        <Menu>
          <MenuTrigger asChild><Button variant="ghost" size="icon" aria-label="New"><Plus size={16} /></Button></MenuTrigger>
          <MenuContent align="end">
            <MenuItem onSelect={() => setDialog({ title: "New folder", initial: "new-folder", submit: (v) => void ops.newFolder(target, v) })}>New folder</MenuItem>
            <MenuItem onSelect={() => setDialog({ title: "New file", initial: "untitled.md", submit: (v) => void ops.newFile(target, v) })}>New file</MenuItem>
          </MenuContent>
        </Menu>
      </div>
      <div className="px-3 pb-2">
        <div className="relative">
          <Search size={13} className="absolute left-2.5 top-[9px] text-faint" />
          <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter files..." className="h-8 bg-field pl-8 text-[12.5px]" aria-label="Filter files" />
        </div>
      </div>
      <ul className="scroll-y min-h-0 flex-1 px-2 pb-3">
        {nodes.map((n) => renderNode(n, 0))}
        {nodes.length === 0 && <li className="px-3 py-6 text-center text-muted">This project has no files yet.</li>}
      </ul>
      <div className="flex h-10 shrink-0 items-center gap-2 px-4 text-[11px] text-muted"><LayoutGrid size={12} className="text-accent" /> Folder with canvas</div>

      <Dialog open={dialog !== null} onOpenChange={(v) => { if (!v) setDialog(null); }}>
        {dialog && <NameForm {...dialog} onClose={() => setDialog(null)} />}
      </Dialog>
    </aside>
  );
}

function NameForm({ title, initial, submit, onClose }: { title: string; initial: string; submit: (v: string) => void; onClose: () => void }) {
  const [v, setV] = useState(initial);
  const go = () => { if (v.trim()) { submit(v.trim()); onClose(); } };
  return (
    <DialogContent title={title} className="w-[min(420px,92vw)]">
      <div className="space-y-4 px-5 py-4">
        <Input autoFocus value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} onFocus={(e) => e.currentTarget.select()} />
        <div className="flex justify-end gap-2"><Button onClick={onClose}>Cancel</Button><Button variant="primary" onClick={go}>Confirm</Button></div>
      </div>
    </DialogContent>
  );
}
