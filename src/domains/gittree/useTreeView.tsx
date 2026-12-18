import { createContext, useContext, useMemo, useRef } from "react";
import type { MutableRefObject } from "react";
import { useGitTreeStore, useProjectStore } from "@/state";
import { applyFilters, buildModel, forcedOpenFor, visibleChildren, type GNode, type Model, type Visibility } from "./model";
import { layoutTree, type Layout } from "./layout";

/** What the canvas offers to the rest of the page (centring depends on its size). */
export interface CanvasApi {
  center: (path: string) => void;
  zoomBy: (factor: number) => void;
}

export interface TreeView {
  model: Model | null;
  vis: Visibility | null;
  forced: Set<string>;
  layout: Layout | null;
  childrenOf: (id: string) => string[];
  changeOrder: string[];
  rootName: string;
  canvas: MutableRefObject<CanvasApi | null>;
  /** The tree search field, for Ctrl/Cmd+F. */
  search: MutableRefObject<HTMLInputElement | null>;
}

const Ctx = createContext<TreeView | null>(null);
export const TreeViewProvider = Ctx.Provider;
export function useTreeView(): TreeView {
  const v = useContext(Ctx);
  if (!v) throw new Error("useTreeView outside the Git Tree page");
  return v;
}

/** Derives the model, filters and layout once per change; everything on the page reads the result. */
export function useBuildTreeView(): TreeView {
  const data = useGitTreeStore((s) => s.data);
  const showIgnored = useGitTreeStore((s) => s.showIgnored);
  const query = useGitTreeStore((s) => s.query);
  const onlyChanged = useGitTreeStore((s) => s.onlyChanged);
  const explicit = useGitTreeStore((s) => s.expanded);
  const rootName = useProjectStore((s) => s.info?.name ?? "project");
  const canvas = useRef<CanvasApi | null>(null);
  const search = useRef<HTMLInputElement | null>(null);

  const model = useMemo(() => (data ? buildModel(data, { rootName, showIgnored }) : null), [data, rootName, showIgnored]);
  const vis = useMemo(() => (model ? applyFilters(model, { query, onlyChanged }) : null), [model, query, onlyChanged]);
  const forced = useMemo(() => (model && vis ? forcedOpenFor(model, vis.matches) : new Set<string>()), [model, vis]);
  const childrenOf = useMemo(
    () => (id: string) => {
      const node: GNode | undefined = model?.nodes.get(id);
      return model && vis && node ? visibleChildren(node, vis, explicit, forced) : [];
    },
    [model, vis, explicit, forced],
  );
  const layout = useMemo(() => (model && vis ? layoutTree(model.root, childrenOf) : null), [model, vis, childrenOf]);
  const changeOrder = useMemo(() => (model && vis ? model.changeOrder.filter((p) => vis.included.has(p)) : []), [model, vis]);

  return useMemo(() => ({ model, vis, forced, layout, childrenOf, changeOrder, rootName, canvas, search }), [model, vis, forced, layout, childrenOf, changeOrder, rootName]);
}
