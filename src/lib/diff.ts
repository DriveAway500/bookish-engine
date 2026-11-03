export type DiffLineType = "ctx" | "add" | "del";
export interface DiffLine { type: DiffLineType; oldNo: number | null; newNo: number | null; text: string }
export interface DiffHunk { header: string; lines: DiffLine[]; /** unchanged lines hidden before this hunk */ gapBefore: number }
export interface ParsedDiff { hunks: DiffHunk[]; additions: number; deletions: number; wordsAdded: number; wordsRemoved: number }

const words = (s: string) => (s.match(/[\p{L}\p{N}'’-]+/gu) ?? []).length;

/** Parses a unified diff (as produced by libgit2 patches). Tolerates missing file headers. */
export function parseUnifiedDiff(textual: string): ParsedDiff {
  const out: ParsedDiff = { hunks: [], additions: 0, deletions: 0, wordsAdded: 0, wordsRemoved: 0 };
  let cur: DiffHunk | null = null;
  let o = 0, n = 0, lastOldEnd = 1;
  for (const raw of textual.split("\n")) {
    const h = raw.match(/^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/);
    if (h) {
      o = +h[1]; n = +h[3];
      cur = { header: raw, lines: [], gapBefore: Math.max(0, o - lastOldEnd) };
      out.hunks.push(cur);
      continue;
    }
    if (!cur) continue;
    if (raw.startsWith("\\")) continue;
    const c = raw[0];
    const text = raw.slice(1);
    if (c === "+") { cur.lines.push({ type: "add", oldNo: null, newNo: n++, text }); out.additions++; out.wordsAdded += words(text); }
    else if (c === "-") { cur.lines.push({ type: "del", oldNo: o++, newNo: null, text }); out.deletions++; out.wordsRemoved += words(text); }
    else if (c === " ") { cur.lines.push({ type: "ctx", oldNo: o++, newNo: n++, text }); }
    else continue;
    lastOldEnd = o;
  }
  return out;
}
