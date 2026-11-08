import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, FileText, Folder, FolderOpen, LayoutGrid, Plus, Search } from "lucide-react";
import { useEditorStore, useProjectStore, useStructureStore, type DirEntryDto } from "@/state";
import { useFileOps, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";
import { Button } from "@/shared/ui/button";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Input, StatusDot } from "@/shared/ui/misc";
import { basename, dirname, isCanvasMetadataPath, isHidden, isMarkdown } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { CANVAS_DRAG_MIME } from "./Canvas";

interface Node { name: string; path: string; dir: boolean; children: Node[] }
interface NameDialog { title: string; initial: string; submit: (value: string) => Promise<unknown> | unknown }

/** Builds a nested tree from the flat backend listing. App metadata stays out of the file UI. */
function buildTree(entries: DirEntryDto[]): Node[] {
  const root: Node = { name: "", path: "", dir: true, children: [] };
  const index = new Map<string, Node>([["", root]]);
  const ensureDir = (path: string): Node => {
    const known = index.get(path);
    if (known) return known;
    const node: Node = { name: basename(path), path, dir: true, children: [] };
    index.set(path, node);
    ensureDir(dirname(path)).children.push(node);
    return node;
  };

  for (const entry of entries) {
    if (isHidden(entry.path) || entry.path === "book.json" || (entry.kind === "File" && isCanvasMetadataPath(entry.path))) continue;
    if (entry.kind === "Dir") ensureDir(entry.path);
    else ensureDir(dirname(entry.path)).children.push({ name: basename(entry.path), path: entry.path, dir: false, children: [] });
  }
  const sort = (node: Node) => {
    node.children.sort((a, b) => a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1);
    node.children.forEach(sort);
  };
  sort(root);
  return root.children;
}

export function FolderTree() {
  const tree = useProjectStore((state) => state.tree);
  const selectedFolder = useStructureStore((state) => state.selectedFolder);
  const activePath = useEditorStore((state) => state.tabs.find((tab) => tab.id === state.activeTabId)?.path ?? null);
  const unversioned = useUnversioned();
  const selectFolder = useSelectFolder();
  const openFile = useOpenFile();
  const ops = useFileOps();
  const [filter, setFilter] = useState("");
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState<NameDialog | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Node | null>(null);

  const nodes = useMemo(() => buildTree(tree), [tree]);
  const canvasFolders = useMemo(() => new Set(
    tree.filter((entry) => entry.kind === "File" && isCanvasMetadataPath(entry.path)).map((entry) => dirname(entry.path)),
  ), [tree]);
  const query = filter.trim().toLowerCase();
  const visible = (node: Node): boolean => !query || node.path.toLowerCase().includes(query) || node.children.some(visible);
  const toggle = (path: string) => setCollapsed((state) => {
    const next = new Set(state);
    if (next.has(path)) next.delete(path); else next.add(path);
    return next;
  });
  const target = selectedFolder ?? "";

  const rename = (node: Node) => setDialog({
    title: `Rename ${node.name}`,
    initial: node.name,
    submit: (value) => ops.rename(node.path, value),
  });

  const renderNode = (node: Node, depth: number) => {
    if (!visible(node)) return null;
    const open = query ? true : !collapsed.has(node.path);
    const isSelected = node.dir && selectedFolder === node.path;
    const isActive = !node.dir && activePath === node.path;
    const canEdit = !node.dir && isMarkdown(node.path);

    return (
      <li key={node.path}>
        <ContextMenu>
          <ContextTrigger asChild>
            <button
              draggable={canEdit}
              onDragStart={(event) => {
                if (canEdit) {
                  event.dataTransfer.setData(CANVAS_DRAG_MIME, node.path);
                  event.dataTransfer.effectAllowed = "copy";
                }
              }}
              onClick={() => {
                if (node.dir) {
                  void selectFolder(node.path);
                  if (collapsed.has(node.path)) toggle(node.path);
                } else if (canEdit) void openFile(node.path);
                else void ops.revealOnDisk(node.path);
              }}
              style={{ paddingLeft: 10 + depth * 18 }}
              className={cn(
                "group flex h-[27px] w-full items-center gap-2 rounded-input pr-2 text-left text-[13px] transition-colors duration-150",
                isSelected || isActive ? "bg-soft font-semibold text-accent" : "text-fg hover:bg-hover",
              )}
            >
              {node.dir ? (
                <span onClick={(event) => { event.stopPropagation(); toggle(node.path); }} className="flex text-muted" role="button" aria-label={open ? "Collapse" : "Expand"}>
                  {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                </span>
              ) : <span className="w-[13px]" />}
              {node.dir
                ? (open ? <FolderOpen size={14} className="shrink-0 text-muted" /> : <Folder size={14} className="shrink-0 text-muted" />)
                : <FileText size={14} className="shrink-0 text-muted" />}
              <span className="truncate">{node.name}</span>
              <span className="ml-auto flex items-center gap-1.5">
                {!node.dir && unversioned.has(node.path) && <StatusDot tone="amber" title="Changes not yet in a version" />}
                {node.dir && canvasFolders.has(node.path) && <LayoutGrid size={11} className="text-accent" aria-label="Has canvas" />}
              </span>
            </button>
          </ContextTrigger>
          <ContextContent>
            {!node.dir && canEdit && <ContextItem onSelect={() => void openFile(node.path)}>Open in editor</ContextItem>}
            {!node.dir && !canEdit && <ContextItem onSelect={() => void ops.revealOnDisk(node.path)}>Reveal on disk</ContextItem>}
            {!node.dir && canEdit && <ContextItem onSelect={() => void ops.revealOnCanvas(node.path)}>Reveal on canvas</ContextItem>}
            {node.dir && <ContextItem onSelect={() => setDialog({ title: "New file", initial: "untitled.md", submit: (value) => ops.newFile(node.path, value) })}>New file here</ContextItem>}
            <ContextItem onSelect={() => rename(node)}>Rename…</ContextItem>
            <ContextItem onSelect={() => setDialog({ title: `Move ${node.name}`, initial: node.path, submit: (value) => ops.move(node.path, value) })}>Move…</ContextItem>
            <ContextSeparator />
            <ContextItem danger onSelect={() => setDeleteTarget(node)}>Move to trash…</ContextItem>
          </ContextContent>
        </ContextMenu>
        {node.dir && open && node.children.length > 0 && <ul>{node.children.map((child) => renderNode(child, depth + 1))}</ul>}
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
            <MenuItem onSelect={() => setDialog({ title: "New folder", initial: "new-folder", submit: (value) => ops.newFolder(target, value) })}>New folder</MenuItem>
            <MenuItem onSelect={() => setDialog({ title: "New file", initial: "untitled.md", submit: (value) => ops.newFile(target, value) })}>New file</MenuItem>
          </MenuContent>
        </Menu>
      </div>
      <div className="px-3 pb-2">
        <div className="relative">
          <Search size={13} className="absolute left-2.5 top-[9px] text-faint" />
          <Input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="Filter files..." className="h-8 bg-field pl-8 text-[12.5px]" aria-label="Filter files" />
        </div>
      </div>
      <ul className="scroll-y min-h-0 flex-1 px-2 pb-3">
        <li>
          <button
            onClick={() => void selectFolder("")}
            className={cn("flex h-[27px] w-full items-center gap-2 rounded-input px-2 text-left text-[13px]", selectedFolder === "" ? "bg-soft font-semibold text-accent" : "text-fg hover:bg-hover")}
          >
            <FolderOpen size={14} className="shrink-0 text-muted" />
            <span>Project root</span>
          </button>
        </li>
        {nodes.map((node) => renderNode(node, 0))}
        {nodes.length === 0 && <li className="px-3 py-6 text-center text-muted">This project has no visible files yet.</li>}
      </ul>
      <div className="flex h-10 shrink-0 items-center gap-2 px-4 text-[11px] text-muted"><LayoutGrid size={12} className="text-accent" /> Folder with canvas</div>

      <Dialog open={dialog !== null} onOpenChange={(isOpen) => { if (!isOpen) setDialog(null); }}>
        {dialog && <NameForm {...dialog} onClose={() => setDialog(null)} />}
      </Dialog>
      <Dialog open={deleteTarget !== null} onOpenChange={(isOpen) => { if (!isOpen) setDeleteTarget(null); }}>
        {deleteTarget && (
          <DialogContent title="Move to trash?" description={`${deleteTarget.name} and its contents will be moved to the operating system trash.`}>
            <div className="flex justify-end gap-2 px-5 py-4">
              <Button onClick={() => setDeleteTarget(null)}>Cancel</Button>
              <Button variant="primary" onClick={async () => {
                const removed = await ops.remove(deleteTarget.path);
                if (removed) setDeleteTarget(null);
              }}>Move to trash</Button>
            </div>
          </DialogContent>
        )}
      </Dialog>
    </aside>
  );
}

function NameForm({ title, initial, submit, onClose }: NameDialog & { onClose: () => void }) {
  const [value, setValue] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const go = async () => {
    if (!value.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      await submit(value.trim());
      onClose();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy(false);
    }
  };
  return (
    <DialogContent title={title} className="w-[min(420px,92vw)]">
      <div className="space-y-4 px-5 py-4">
        <Input autoFocus value={value} onChange={(event) => setValue(event.target.value)} onKeyDown={(event) => event.key === "Enter" && void go()} onFocus={(event) => event.currentTarget.select()} />
        {error && <p role="alert" className="text-xs text-danger">{error}</p>}
        <div className="flex justify-end gap-2"><Button disabled={busy} onClick={onClose}>Cancel</Button><Button variant="primary" disabled={busy || !value.trim()} onClick={() => void go()}>{busy ? "Working…" : "Confirm"}</Button></div>
      </div>
    </DialogContent>
  );
}
