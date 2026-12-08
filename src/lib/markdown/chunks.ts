import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import { unified } from "unified";

/** Where each document of a combined source starts, and the folder its relative references resolve against. */
export interface SourceSegment { start: number; baseDir: string }

export interface Chunk { key: string; text: string; baseDir: string }

/** A top-level block of the Markdown AST. `def` = link reference definition (renders nothing). */
export interface Block { start: number; end: number; def: boolean }

const MIN_CHARS = 800;
const MAX_CHARS = 6000;

// Same parser and GFM extension as the renderer, so block boundaries match what is rendered.
const parser = unified().use(remarkParse).use(remarkGfm).freeze();

interface MdNode { type: string; children?: MdNode[]; position?: { start: { offset?: number }; end: { offset?: number } } }

/**
 * The top-level blocks of `source`, from the Markdown AST (never line ranges or patterns), so code fences,
 * lists, tables and quotes are never cut. This is the expensive part: it runs in a worker for big documents.
 *
 * `null` when the document cannot be split without changing its meaning: footnotes (numbering and ids are
 * document-wide) or link definitions nested inside other blocks. The caller then renders it whole.
 */
export function scanBlocks(source: string): Block[] | null {
  const root = parser.parse(source) as unknown as MdNode;
  const top = root.children ?? [];
  const stack: MdNode[] = top.filter((n) => n.type !== "definition");
  while (stack.length) {
    const node = stack.pop()!;
    if (node.type === "footnoteDefinition" || node.type === "definition") return null;
    if (node.children) stack.push(...node.children);
  }
  const blocks: Block[] = [];
  for (const node of top) {
    const start = node.position?.start.offset, end = node.position?.end.offset;
    if (start === undefined || end === undefined) return null;
    blocks.push({ start, end, def: node.type === "definition" });
  }
  return blocks;
}

function fnv(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) { h ^= text.charCodeAt(i); h = Math.imul(h, 0x01000193); }
  return h >>> 0;
}

function baseDirAt(segments: SourceSegment[] | undefined, fallback: string, offset: number): string {
  if (!segments?.length) return fallback;
  let lo = 0, hi = segments.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (segments[mid]!.start <= offset) lo = mid; else hi = mid - 1;
  }
  return segments[lo]!.baseDir;
}

/**
 * Groups consecutive blocks into chunks that render independently and are memoised by content: editing one
 * place re-renders one chunk. Boundaries are content-defined (a block whose hash hits an anchor ends a chunk
 * once it is big enough), so inserting text near the top does not reshuffle every chunk below it. A chunk
 * never mixes documents that resolve images differently. Link definitions are document-wide, so every chunk
 * carries them.
 */
export function groupBlocks(source: string, blocks: Block[], segments?: SourceSegment[], fallbackBaseDir = ""): Chunk[] {
  const defs = blocks.filter((b) => b.def).map((b) => source.slice(b.start, b.end)).join("\n");
  const tail = defs ? `\n\n${defs}` : "";
  const chunks: Chunk[] = [];
  const seen = new Map<number, number>();
  let from = -1, to = 0, dir = fallbackBaseDir;

  const flush = () => {
    if (from < 0) return;
    const text = source.slice(from, to) + tail;
    const h = fnv(text);
    const n = (seen.get(h) ?? 0) + 1;
    seen.set(h, n);
    chunks.push({ key: `${h.toString(36)}:${n}`, text, baseDir: dir });
    from = -1;
  };

  for (const b of blocks) {
    if (b.def) continue;
    const nodeDir = baseDirAt(segments, fallbackBaseDir, b.start);
    if (from >= 0 && nodeDir !== dir) flush();
    if (from < 0) { from = b.start; dir = nodeDir; }
    to = b.end;
    const size = to - from;
    if (size >= MAX_CHARS || (size >= MIN_CHARS && (fnv(source.slice(b.start, b.end)) & 3) === 0)) flush();
  }
  flush();
  return chunks;
}

/** Synchronous convenience for small sources. */
export function splitChunks(source: string, segments?: SourceSegment[], fallbackBaseDir = ""): Chunk[] | null {
  const blocks = scanBlocks(source);
  return blocks ? groupBlocks(source, blocks, segments, fallbackBaseDir) : null;
}
