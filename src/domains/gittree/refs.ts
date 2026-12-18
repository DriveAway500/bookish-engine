import type { GitRefs, ResolvedRef } from "@/backend/types";
import { REF_EMPTY_TREE, REF_INDEX, REF_WORKING_TREE } from "@/backend/types";

export const SPECIAL_LABEL: Record<string, string> = {
  [REF_WORKING_TREE]: "Working Tree",
  [REF_INDEX]: "Index",
  [REF_EMPTY_TREE]: "Empty tree",
};

/** What the selector shows for a reference text. */
export const refLabel = (spec: string) => SPECIAL_LABEL[spec] ?? spec.replace(/^refs\/(heads|tags|remotes)\//, "");

export interface Preset { id: string; label: string; title: string; base: string; target: string; mergeBase: boolean }

/** Ready-made comparisons. `A...B` presets say so, because they differ from `A..B`. */
export function presetsFor(refs: GitRefs | null, headHasParent: boolean): Preset[] {
  if (!refs) return [];
  const p = (id: string, label: string, base: string, target: string, title: string, mergeBase = false): Preset => ({ id, label, title, base, target, mergeBase });
  if (refs.head.unborn) {
    return [
      p("empty-index", "Empty tree → Index", REF_EMPTY_TREE, REF_INDEX, "Everything that is staged"),
      p("index-work", "Index → Working Tree", REF_INDEX, REF_WORKING_TREE, "Changes that are not staged yet"),
      p("empty-work", "Empty tree → Working Tree", REF_EMPTY_TREE, REF_WORKING_TREE, "All the files of the project: staged, unstaged and untracked"),
    ];
  }
  const out = [
    p("head-work", "HEAD → Working Tree", "HEAD", REF_WORKING_TREE, "Everything changed since the last version"),
    p("head-index", "HEAD → Index", "HEAD", REF_INDEX, "What is staged"),
    p("index-work", "Index → Working Tree", REF_INDEX, REF_WORKING_TREE, "What is not staged yet"),
  ];
  if (headHasParent) out.push(p("prev-head", "HEAD~1 → HEAD", "HEAD~1", "HEAD", "What the last version changed"));
  const current = refs.head.branch;
  const other = refs.branches.find((b) => (b.name === "main" || b.name === "master") && b.name !== current) ?? refs.branches.find((b) => b.name !== current);
  if (other) out.push(p("merge-base", `${other.name}...HEAD (merge base)`, other.spec, "HEAD", `Changes on HEAD since it diverged from ${other.name} (A...B)`, true));
  return out;
}

/** Index of the parent `base` stands for, when `target` is a merge commit. */
export function parentIndex(base: ResolvedRef | null, target: ResolvedRef | null): number | null {
  if (!base || !target || target.kind !== "commit" || target.parents.length < 2 || base.id === null) return null;
  const i = target.parents.indexOf(base.id);
  return i >= 0 ? i : null;
}

export const ordinal = (n: number) => (n === 0 ? "1st" : n === 1 ? "2nd" : n === 2 ? "3rd" : `${n + 1}th`);
