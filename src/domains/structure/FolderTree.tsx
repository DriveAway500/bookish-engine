import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, ChevronRight, ExternalLink, FileText, FileUp, Folder, FolderOpen, Image as ImageIcon, LayoutGrid, Plus } from "lucide-react";
import type { DragEvent, KeyboardEvent } from "react";
import { useEditorStore, useProjectStore, useStructureStore, type DirEntryDto } from "@/state";
import { useFileOps, useImport, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { Button } from "@/shared/ui/button";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Input, StatusDot } from "@/shared/ui/misc";
import { basename, dirname, isCanvasFile, isHidden, isImage, isMarkdown, join } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { CANVAS_DRAG_MIME } from "./Canvas";
import { canDropPathInto, useTreeDropHover } from "./treeDrop";

interface Node { name: string; path: string; dir: boolean; children: Node[] }
interface NameDialog { title: string; initial: string; submit: (value: string) => Promise<unknown> | unknown }
interface InlineRename { path: string; value: string; error: string | null }

const TREE_MOVE_MIME = "application/x-mosaic-tree-path";
const CLICK_DELAY_MS = 180;

/** Builds a nested tree from the flat backend listing (hidden entries are not shown). */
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
    if (isHidden(entry.path)) continue;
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
  const { importImages, importMarkdown } = useImport();
  // The import hook currently exposes separate pickers for images and Markdown.
  const importFiles = async () => { await importImages(); await importMarkdown(); };
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState<NameDialog | null>(null);
  const [renameDraft, setRenameDraft] = useState<InlineRename | null>(null);
  const renameBusy = useRef(false);
  const cancelRename = useRef(false);
  const clickTimer = useRef<number | null>(null);
  const cancelPendingClick = () => {
    if (clickTimer.current === null) return;
    window.clearTimeout(clickTimer.current);
    clickTimer.current = null;
  };
  useEffect(() => cancelPendingClick, []);
  const [deleteTarget, setDeleteTarget] = useState<Node | null>(null);
  const [focusedPath, setFocusedPath] = useState<string | null>(null);
  const [draggedNode, setDraggedNode] = useState<{ path: string; dir: boolean } | null>(null);
  const [dropTargetPath, setDropTargetPath] = useState<string | null>(null);
  const canvasHover = useTreeDropHover(); // folder under a piece being dragged from the canvas
  const activeDrop = dropTargetPath ?? canvasHover;

  const nodes = useMemo(() => buildTree(tree), [tree]);
  const canvasFolders = useMemo(() => {
    const withCanvasFiles = new Set<string>();
    for (const entry of tree) {
      if (entry.kind !== "File" || !isCanvasFile(entry.path) || isHidden(entry.path)) continue;
      for (let dir = dirname(entry.path); dir !== "" && !withCanvasFiles.has(dir); dir = dirname(dir)) withCanvasFiles.add(dir);
    }
    return new Set(tree
      .filter((entry) => entry.kind === "Dir" && !isHidden(entry.path) && withCanvasFiles.has(entry.path))
      .map((entry) => entry.path));
  }, [tree]);
  const toggle = (path: string) => setCollapsed((state) => {
    const next = new Set(state);
    if (next.has(path)) next.delete(path); else next.add(path);
    return next;
  });
  const target = selectedFolder ?? "";

  const activateNode = (node: Node) => {
    if (node.dir) {
      void selectFolder(node.path);
      setCollapsed((state) => {
        if (!state.has(node.path)) return state;
        const next = new Set(state);
        next.delete(node.path);
        return next;
      });
    } else if (isMarkdown(node.path)) void openFile(node.path);
    else void ops.revealOnDisk(node.path);
  };

  /** Where a drop on this row lands: a folder row is its own target, a file row targets its parent folder. */
  const dropFolderOf = (node: Node) => (node.dir ? node.path : dirname(node.path));

  const handleFolderDragOver = (event: DragEvent<HTMLElement>, folderPath: string) => {
    if (!event.dataTransfer.types.includes(TREE_MOVE_MIME) || !draggedNode) return;
    event.stopPropagation(); // the innermost zone wins; otherwise the drop would bubble up to an ancestor folder
    if (!canDropPathInto(draggedNode.path, draggedNode.dir, folderPath)) {
      setDropTargetPath((current) => current === folderPath ? null : current);
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    setDropTargetPath(folderPath);
  };

  const handleFolderDrop = (event: DragEvent<HTMLElement>, folderPath: string) => {
    if (!event.dataTransfer.types.includes(TREE_MOVE_MIME)) return;
    event.stopPropagation();
    event.preventDefault();
    setDropTargetPath(null);
    const sourcePath = event.dataTransfer.getData(TREE_MOVE_MIME);
    const source = tree.find((entry) => entry.path === sourcePath);
    if (!source || !canDropPathInto(sourcePath, source.kind === "Dir", folderPath)) return;
    void ops.move(sourcePath, join(folderPath, basename(sourcePath))).catch(() => undefined);
  };

  const beginRename = (node: Node) => {
    cancelPendingClick();
    cancelRename.current = false;
    setRenameDraft({ path: node.path, value: node.name, error: null });
  };

  const commitRename = async () => {
    const draft = renameDraft;
    if (!draft || renameBusy.current) return;
    if (cancelRename.current) {
      cancelRename.current = false;
      return;
    }

    const value = draft.value.trim();
    if (!value) {
      setRenameDraft({ ...draft, error: "Name cannot be empty." });
      return;
    }
    if (value === basename(draft.path)) {
      setRenameDraft(null);
      return;
    }

    renameBusy.current = true;
    try {
      await ops.rename(draft.path, value);
      setRenameDraft(null);
    } catch (caught) {
      setRenameDraft((current) => current?.path === draft.path
        ? { ...current, error: caught instanceof Error ? caught.message : String(caught) }
        : current);
    } finally {
      renameBusy.current = false;
    }
  };

  const cancelInlineRename = () => {
    cancelRename.current = true;
    setRenameDraft(null);
  };

  const createFile = (folderPath: string) => setDialog({
    title: "New file",
    initial: "untitled.md",
    submit: (value) => ops.newFile(folderPath, value),
  });

  const createFolder = (folderPath: string) => setDialog({
    title: "New folder",
    initial: "new-folder",
    submit: (value) => ops.newFolder(folderPath, value),
  });

  const importIntoFolder = async (folderPath: string) => {
    if (useStructureStore.getState().selectedFolder !== folderPath) await selectFolder(folderPath);
    await importFiles();
  };

  const moveNode = (node: Node) => setDialog({
    title: `Move ${node.name}`,
    initial: node.path,
    submit: (value) => ops.move(node.path, value),
  });

  const handleTreeKeyDown = (event: KeyboardEvent<HTMLElement>, node: Node | null) => {
    const root = event.currentTarget.closest<HTMLElement>("[role=tree]");
    const items = root ? Array.from(root.querySelectorAll<HTMLElement>("[role=treeitem]")) : [];
    const currentItem = event.currentTarget.matches("[role=treeitem]")
      ? event.currentTarget
      : event.currentTarget.closest("li")?.querySelector<HTMLElement>("[role=treeitem]");
    const index = currentItem ? items.indexOf(currentItem) : -1;
    const focus = (item?: HTMLElement | null) => item?.focus();

    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        focus(items[index + 1]);
        break;
      case "ArrowUp":
        event.preventDefault();
        focus(items[index - 1]);
        break;
      case "Home":
        event.preventDefault();
        focus(items[0]);
        break;
      case "End":
        event.preventDefault();
        focus(items[items.length - 1]);
        break;
      case "ArrowRight":
        if (node?.dir) {
          event.preventDefault();
          if (collapsed.has(node.path)) toggle(node.path);
          else {
            const child = event.currentTarget.closest("li")?.querySelector<HTMLButtonElement>(":scope > ul[role=group] [role=treeitem]");
            focus(child);
          }
        } else if (!node) {
          event.preventDefault();
          focus(items[1]);
        }
        break;
      case "ArrowLeft":
        if (node?.dir && !collapsed.has(node.path)) {
          event.preventDefault();
          toggle(node.path);
        } else {
          event.preventDefault();
          const parentList = event.currentTarget.closest("ul[role=group]");
          const parentItem = parentList?.parentElement?.querySelector<HTMLButtonElement>(":scope > div [role=treeitem]");
          focus(parentItem ?? (node ? items[0] : undefined));
        }
        break;
      case "Enter":
      case " ":
        event.preventDefault();
        event.currentTarget.click();
        break;
    }
  };

  const renderFolderCommands = (folderPath: string) => (
    <>
      <ContextItem onSelect={() => createFile(folderPath)}>New file here</ContextItem>
      <ContextItem onSelect={() => createFolder(folderPath)}>New folder here</ContextItem>
      <ContextItem onSelect={() => void importIntoFolder(folderPath)}>
        <FileUp size={14} />Import files…
      </ContextItem>
    </>
  );

  const renderNode = (node: Node, depth: number) => {
    const open = !collapsed.has(node.path);
    const isSelected = node.dir && selectedFolder === node.path;
    const isActive = !node.dir && activePath === node.path;
    const canEdit = !node.dir && isMarkdown(node.path);
    const isImg = !node.dir && isImage(node.path);
    const canAddToCanvas = canEdit || isImg || (node.dir && canvasFolders.has(node.path));
    const hasChildren = node.dir && node.children.length > 0;
    const activeRename = renameDraft?.path === node.path ? renameDraft : null;
    const isRenaming = activeRename !== null;

    return (
      <li key={node.path} role="none" className={cn(node.dir && activeDrop === node.path && "rounded-input bg-soft/40 ring-1 ring-accent")}>
        <ContextMenu>
          <ContextTrigger asChild>
            <div
              data-tree-drop={dropFolderOf(node)}
              className="group flex min-w-0 items-center rounded-input pr-1 hover:bg-hover"
              onContextMenu={cancelPendingClick}
              onDragOver={(event) => handleFolderDragOver(event, dropFolderOf(node))}
              onDrop={(event) => handleFolderDrop(event, dropFolderOf(node))}
            >
              {hasChildren ? (
                <button
                  type="button"
                  tabIndex={-1}
                  aria-label={open ? `Collapse ${node.name}` : `Expand ${node.name}`}
                  aria-expanded={open}
                  onFocus={() => setFocusedPath(node.path)}
                  onKeyDown={(event) => handleTreeKeyDown(event, node)}
                  onClick={(event) => { event.stopPropagation(); toggle(node.path); }}
                  className="ml-1 flex h-6 w-5 shrink-0 items-center justify-center rounded text-muted hover:bg-soft hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
                >
                  {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                </button>
              ) : <span className="w-6 shrink-0" />}

              {isRenaming ? (
                <div
                  role="treeitem"
                  tabIndex={-1}
                  aria-level={depth + 1}
                  aria-expanded={hasChildren ? open : undefined}
                  aria-selected={isSelected || isActive}
                  data-tree-path={node.path}
                  onFocus={(event) => event.currentTarget.querySelector("input")?.focus()}
                  className="flex h-[27px] min-w-0 flex-1 items-center gap-2 rounded-input pr-2 text-left text-[13px] text-fg"
                  style={{ paddingLeft: 4 + depth * 18 }}
                >
                  {node.dir
                    ? (open ? <FolderOpen size={14} className="shrink-0 text-muted" /> : <Folder size={14} className="shrink-0 text-muted" />)
                    : isImg ? <ImageIcon size={14} className="shrink-0 text-muted" /> : canEdit ? <FileText size={14} className="shrink-0 text-muted" /> : <ExternalLink size={14} className="shrink-0 text-muted" />}
                  <input
                    autoFocus
                    value={activeRename.value}
                    aria-label={`Rename ${node.name}`}
                    aria-invalid={Boolean(activeRename.error)}
                    title={activeRename.error ?? undefined}
                    onFocus={(event) => { setFocusedPath(node.path); event.currentTarget.select(); }}
                    onChange={(event) => setRenameDraft((current) => current ? { ...current, value: event.target.value, error: null } : current)}
                    onBlur={() => void commitRename()}
                    onKeyDown={(event) => {
                      event.stopPropagation();
                      if (event.key === "Enter") {
                        event.preventDefault();
                        void commitRename();
                      } else if (event.key === "Escape") {
                        event.preventDefault();
                        cancelInlineRename();
                      }
                    }}
                    className={cn("h-6 min-w-0 flex-1 rounded border bg-card px-1.5 text-[13px] text-fg outline-none", activeRename.error ? "border-danger" : "border-accent")}
                  />
                  <span className="ml-auto flex shrink-0 items-center gap-1.5">
                    {!node.dir && unversioned.has(node.path) && <StatusDot tone="amber" title="Changes not yet in a version" />}
                    {node.dir && canvasFolders.has(node.path) && <LayoutGrid size={11} className="text-accent" aria-label="Contains Markdown documents" />}
                  </span>
                </div>
              ) : (
                <button
                  type="button"
                  role="treeitem"
                  aria-level={depth + 1}
                  aria-expanded={hasChildren ? open : undefined}
                  aria-selected={isSelected || isActive}
                  data-tree-path={node.path}
                  tabIndex={focusedPath !== null ? (focusedPath === node.path ? 0 : -1) : isSelected || isActive ? 0 : -1}
                  onFocus={() => setFocusedPath(node.path)}
                  draggable
                  onDragStart={(event) => {
                    cancelPendingClick();
                    setDraggedNode(node);
                    event.dataTransfer.setData(TREE_MOVE_MIME, node.path);
                    if (canAddToCanvas) event.dataTransfer.setData(CANVAS_DRAG_MIME, node.path);
                    event.dataTransfer.effectAllowed = canAddToCanvas ? "copyMove" : "move";
                  }}
                  onDragEnd={() => { setDraggedNode(null); setDropTargetPath(null); }}
                  onClick={(event) => {
                    cancelPendingClick();
                    if (event.detail === 0) activateNode(node);
                    else if (event.detail === 1) {
                      clickTimer.current = window.setTimeout(() => {
                        clickTimer.current = null;
                        activateNode(node);
                      }, CLICK_DELAY_MS);
                    }
                  }}
                  onDoubleClick={(event) => {
                    event.preventDefault();
                    event.stopPropagation();
                    beginRename(node);
                  }}
                  onKeyDown={(event) => handleTreeKeyDown(event, node)}
                  title={canAddToCanvas ? `Drag to a canvas to add ${node.name}` : node.dir ? node.path : `${node.path} · Reveal on disk`}
                  style={{ paddingLeft: 4 + depth * 18 }}
                  className={cn(
                    "flex h-[27px] min-w-0 flex-1 items-center gap-2 rounded-input pr-2 text-left text-[13px] transition-colors duration-150 focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent",
                    isSelected || isActive ? "bg-soft font-semibold text-accent" : "text-fg",
                  )}
                >
                  {node.dir
                    ? (open ? <FolderOpen size={14} className="shrink-0 text-muted" /> : <Folder size={14} className="shrink-0 text-muted" />)
                    : isImg ? <ImageIcon size={14} className="shrink-0 text-muted" /> : canEdit ? <FileText size={14} className="shrink-0 text-muted" /> : <ExternalLink size={14} className="shrink-0 text-muted" />}
                  <span className="truncate">{node.name}</span>
                  <span className="ml-auto flex shrink-0 items-center gap-1.5">
                    {!node.dir && unversioned.has(node.path) && <StatusDot tone="amber" title="Changes not yet in a version" />}
                    {node.dir && canvasFolders.has(node.path) && <LayoutGrid size={11} className="text-accent" aria-label="Contains Markdown documents" />}
                  </span>
                </button>
              )}
            </div>
          </ContextTrigger>
          <ContextContent>
            {node.dir ? (
              <>
                <ContextItem onSelect={() => {
                  void selectFolder(node.path);
                  if (collapsed.has(node.path)) toggle(node.path);
                }}>Open folder canvas</ContextItem>
                <ContextItem onSelect={() => void ops.revealOnDisk(node.path)}>Reveal on disk</ContextItem>
                <ContextSeparator />
                {renderFolderCommands(node.path)}
              </>
            ) : (
              <>
                {canEdit && <ContextItem onSelect={() => void openFile(node.path)}>Open in editor</ContextItem>}
                <ContextItem onSelect={() => void ops.openInExternalEditor(node.path)}>Open in external editor</ContextItem>
                <ContextItem onSelect={() => void ops.viewHistory(node.path)}>View history</ContextItem>
                <ContextItem onSelect={() => void ops.revealOnDisk(node.path)}>Reveal on disk</ContextItem>
                {(canEdit || isImg) && <ContextItem onSelect={() => void ops.revealOnCanvas(node.path)}>Reveal on canvas</ContextItem>}
              </>
            )}
            <ContextSeparator />
            <ContextItem onSelect={() => beginRename(node)}>Rename</ContextItem>
            <ContextItem onSelect={() => moveNode(node)}>Move…</ContextItem>
            <ContextSeparator />
            <ContextItem danger onSelect={() => setDeleteTarget(node)}>Move to trash…</ContextItem>
          </ContextContent>
        </ContextMenu>
        {node.dir && open && node.children.length > 0 && <ul role="group">{node.children.map((child) => renderNode(child, depth + 1))}</ul>}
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
            <MenuItem onSelect={() => createFolder(target)}>New folder</MenuItem>
            <MenuItem onSelect={() => createFile(target)}>New file</MenuItem>
            <MenuSeparator />
            <MenuItem onSelect={() => void importIntoFolder(target)}><FileUp size={14} />Import files…</MenuItem>
          </MenuContent>
        </Menu>
      </div>
      <ul
        role="tree"
        aria-label="Project files"
        data-tree-drop=""
        onDragOver={(event) => handleFolderDragOver(event, "")}
        onDrop={(event) => handleFolderDrop(event, "")}
        onDragLeave={(event) => { const next = event.relatedTarget; if (!(next instanceof Element) || !event.currentTarget.contains(next)) setDropTargetPath(null); }}
        className={cn("scroll-y min-h-0 flex-1 px-2 pb-3", activeDrop === "" && "rounded-input ring-1 ring-inset ring-accent")}
      >
        <li role="none">
          <ContextMenu>
            <ContextTrigger asChild>
              <button
                type="button"
                role="treeitem"
                aria-level={1}
                aria-selected={selectedFolder === ""}
                data-tree-path=""
                tabIndex={focusedPath !== null ? (focusedPath === "" ? 0 : -1) : selectedFolder === "" || selectedFolder === null ? 0 : -1}
                onFocus={() => setFocusedPath("")}
                onClick={() => void selectFolder("")}
                onKeyDown={(event) => handleTreeKeyDown(event, null)}
                className={cn("flex h-[27px] w-full items-center gap-2 rounded-input px-2 text-left text-[13px] focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent", selectedFolder === "" ? "bg-soft font-semibold text-accent" : "text-fg hover:bg-hover")}
              >
                <FolderOpen size={14} className="shrink-0 text-muted" />
                <span>Project root</span>
              </button>
            </ContextTrigger>
            <ContextContent>
              <ContextItem onSelect={() => void selectFolder("")}>Open root canvas</ContextItem>
              <ContextSeparator />
              {renderFolderCommands("")}
            </ContextContent>
          </ContextMenu>
        </li>
        {nodes.map((node) => renderNode(node, 0))}
        {nodes.length === 0 && <li role="none" className="px-3 py-6 text-center text-muted">This project has no visible files yet.</li>}
      </ul>
      <div className="flex min-h-10 shrink-0 flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2 text-[10px] text-muted">
      </div>

      <Dialog open={dialog !== null} onOpenChange={(isOpen) => { if (!isOpen) setDialog(null); }}>
        {dialog && <NameForm {...dialog} onClose={() => setDialog(null)} />}
      </Dialog>
      <Dialog open={deleteTarget !== null} onOpenChange={(isOpen) => { if (!isOpen) setDeleteTarget(null); }}>
        {deleteTarget && (
          <DialogContent title="Move to trash?" description={`${deleteTarget.path} and its contents will be moved to the operating system trash.`}>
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
