import { memo, startTransition, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { BaseDirContext } from "./assets";
import { groupBlocks, type Block, type Chunk as ChunkData, type SourceSegment } from "./chunks";
import { requestBlocks } from "./blocksClient";
import { components } from "./components";

// Stable across renders: react-markdown rebuilds its pipeline when these change.
const remarkPlugins = [remarkGfm];

type HastNode = { type: string; tagName?: string; children?: HastNode[] };

/** Drops the first `<h1>` of a document (for callers that show the title elsewhere). */
function rehypeSkipFirstH1() {
  const strip = (node: HastNode): boolean => {
    const kids = node.children;
    if (!kids) return false;
    for (let i = 0; i < kids.length; i++) {
      const kid = kids[i]!;
      if (kid.type === "element" && kid.tagName === "h1") { kids.splice(i, 1); return true; }
      if (strip(kid)) return true;
    }
    return false;
  };
  return (tree: HastNode) => { strip(tree); };
}
const skipPlugins = [rehypeSkipFirstH1];
const noPlugins: never[] = [];

/**
 * Below this size one pass is cheaper than splitting first: a 16 KB document renders in ~65 ms either way,
 * while splitting adds its own parse (see PERFORMANCE.md). Above it, block scanning moves to a worker.
 */
const CHUNK_FROM_CHARS = 24_000;

type SourceNode = {
  type: string;
  tagName?: string;
  children?: SourceNode[];
  position?: { start?: { offset?: number } };
  properties?: Record<string, unknown>;
};

function trackSource(segments: SourceSegment[], sourceStart: number) {
  return () => (tree: SourceNode) => {
    const visit = (node: SourceNode) => {
      const offset = node.position?.start?.offset;
      if (node.type === "element" && offset !== undefined) {
        const absoluteOffset = sourceStart + offset;
        let segment: SourceSegment | undefined;
        for (const candidate of segments) {
          if (candidate.start > absoluteOffset) break;
          segment = candidate;
        }
        if (segment?.occurrence !== undefined) {
          node.properties ??= {};
          node.properties["data-book-occurrence"] = segment.occurrence;
          if (segment.path !== undefined) node.properties["data-book-path"] = segment.path;
        }
      }
      node.children?.forEach(visit);
    };
    visit(tree);
  };
}

const Chunk = memo(function Chunk({ text, baseDir, skipFirstH1, segments, sourceStart }: {
  text: string;
  baseDir: string;
  skipFirstH1: boolean;
  segments?: SourceSegment[];
  sourceStart: number;
}) {
  const rehypePlugins = useMemo(() => segments?.some((segment) => segment.occurrence !== undefined)
    ? [trackSource(segments, sourceStart)]
    : [], [segments, sourceStart]);
  return (
    <BaseDirContext.Provider value={baseDir}>
      <ReactMarkdown remarkPlugins={remarkPlugins} rehypePlugins={[...(skipFirstH1 ? skipPlugins : noPlugins), ...rehypePlugins]} components={components}>
        {text}
      </ReactMarkdown>
    </BaseDirContext.Provider>
  );
});

export interface MarkdownProps {
  source: string;
  skipFirstH1?: boolean;
  className?: string;
  /** Folder of the document, for relative image references. */
  baseDir?: string;
  /** For a source that joins several documents: where each one starts. */
  segments?: SourceSegment[];
}

/** Chunks mounted at once on first render; the rest follow in time-sliced steps. */
const FIRST_CHUNKS = 10;
const STEP_CHUNKS = 30;

type Scan = { source: string; segments?: SourceSegment[]; baseDir: string; blocks: Block[] | null };

/**
 * The chunks to render, found by scanning the Markdown AST in a worker. Until the answer for the newest
 * text arrives, the last complete result stays on screen (`undefined` on the very first render). `null`
 * means "render the whole text in one pass" (small source, or one that cannot be split safely).
 */
interface ChunkView {
  chunks: ChunkData[] | null;
  /** Metadata must belong to the same source snapshot as `chunks`. */
  segments?: SourceSegment[];
  baseDir: string;
}

function useChunks(source: string, segments: SourceSegment[] | undefined, baseDir: string, enabled: boolean): ChunkView | null | undefined {
  const owner = useRef({}).current;
  const split = enabled && source.length >= CHUNK_FROM_CHARS;
  const [scan, setScan] = useState<Scan | null>(null);

  useEffect(() => {
    if (!split) return;
    let live = true;
    void requestBlocks(owner, source).then((blocks) => {
      if (live && blocks !== undefined) setScan({ source, segments, baseDir, blocks });
    });
    return () => { live = false; };
  }, [split, source, segments, baseDir, owner]);

  // Keep the last complete render while a new scan is pending, but keep its source metadata
  // attached to it. Returning only `chunks` here caused MarkdownImpl to combine old chunk text
  // with the newest SourceSegment array, assigning clicks to unrelated files/occurrences.
  const result = useMemo<ChunkView | undefined>(() => {
    if (!split || !scan) return undefined;
    return {
      chunks: scan.blocks ? groupBlocks(scan.source, scan.blocks, scan.segments, scan.baseDir) : null,
      segments: scan.segments,
      baseDir: scan.baseDir,
    };
  }, [split, scan]);

  return split ? result : null;
}

function MarkdownImpl({ source, skipFirstH1 = false, className, baseDir = "", segments }: MarkdownProps) {
  const chunkView = useChunks(source, segments, baseDir, !skipFirstH1);
  const [limit, setLimit] = useState(FIRST_CHUNKS);
  const chunks = chunkView?.chunks;
  const total = chunks?.length ?? 0;

  // Mount the rest of a long document in time-sliced steps: typing and scrolling keep priority.
  useEffect(() => {
    if (limit < total) startTransition(() => setLimit((l) => Math.min(total, l + STEP_CHUNKS)));
  }, [limit, total]);

  const rootClass = className ? `md-root ${className}` : "md-root";
  if (chunkView === undefined) return <div className={rootClass} aria-busy="true" />;

  // A successful chunk result carries its own segment map and base directory. The unchunked
  // fallback uses the current source and its current metadata as one coherent snapshot.
  const renderSegments = chunks ? chunkView?.segments : segments;
  const renderBaseDir = chunks ? (chunkView?.baseDir ?? baseDir) : baseDir;
  return (
    <div className={rootClass}>
      {chunks
        ? chunks.slice(0, limit).map((c) => <Chunk key={c.key} text={c.text} baseDir={c.baseDir} skipFirstH1={false} segments={renderSegments} sourceStart={c.sourceStart} />)
        : <Chunk text={source} baseDir={renderSegments?.[0]?.baseDir ?? renderBaseDir} skipFirstH1={skipFirstH1} segments={renderSegments} sourceStart={0} />}
    </div>
  );
}

export const Markdown = memo(MarkdownImpl);

/**
 * The value to render while it is being edited: typing keeps priority (the preview is a deferred render
 * React can interrupt) and, for larger documents (`size`), bursts of changes collapse into one update.
 * Works on any snapshot, so text and data derived from it always travel together.
 */
export function usePreviewValue<T>(value: T, size: number): T {
  const [settled, setSettled] = useState(value);
  const delay = Math.min(150, Math.floor(size / 1500));
  // Small documents follow the text immediately; keep `settled` in step so growing past the
  // threshold never shows text from before.
  if (delay === 0 && settled !== value) setSettled(value);
  useEffect(() => {
    if (delay === 0) return;
    const timer = setTimeout(() => setSettled(value), delay);
    return () => clearTimeout(timer);
  }, [value, delay]);
  return useDeferredValue(delay === 0 ? value : settled);
}

export const usePreviewSource = (source: string) => usePreviewValue(source, source.length);
