import { useEffect, useMemo, useRef } from "react";
import { useBookStore } from "@/state";
import { useOpenFile } from "@/hooks";
import { EmptyState } from "@/shared/ui/misc";
import { Markdown, usePreviewValue, type SourceSegment } from "@/lib/markdown";
import { imageItemMarkdown } from "@/lib/assetRefs";
import { dirname, isImage } from "@/lib/paths";

interface Snapshot { source: string; segments: SourceSegment[] }

export function Manuscript({ selectedOccurrence, scrollRequest, onSelectOccurrence }: {
  selectedOccurrence: number | null;
  scrollRequest: number;
  onSelectOccurrence: (index: number) => void;
}) {
  const order = useBookStore((s) => s.readingOrder);
  const docs = useBookStore((s) => s.docs);
  const openFile = useOpenFile();
  const scrollContainer = useRef<HTMLDivElement>(null);

  // Treat every occurrence in reading order as part of one continuous Markdown file; an image item is
  // an ordinary Markdown image in its place in the sequence. Only trim boundary newlines; leading spaces
  // inside content can be meaningful Markdown. `segments` records where each document starts, so its
  // relative image references resolve against its own folder.
  const snapshot = useMemo<Snapshot>(() => {
    const parts: { text: string; baseDir: string; path: string; occurrence: number }[] = [];
    for (const [occurrence, path] of order.entries()) {
      if (isImage(path)) { parts.push({ text: imageItemMarkdown(path), baseDir: "", path, occurrence }); continue; }
      const text = docs[path]?.text ?? "";
      if (text.trim().length === 0) continue;
      parts.push({ text: text.replace(/^(?:\r?\n)+|(?:\r?\n)+$/g, ""), baseDir: dirname(path), path, occurrence });
    }
    const segments: SourceSegment[] = [];
    let offset = 0;
    for (const part of parts) {
      segments.push({ start: offset, baseDir: part.baseDir, path: part.path, occurrence: part.occurrence });
      offset += part.text.length + 2;
    }
    return { source: parts.map((p) => p.text).join("\n\n"), segments };
  }, [order, docs]);

  const shown = usePreviewValue(snapshot, snapshot.source.length);

  useEffect(() => {
    const container = scrollContainer.current;
    if (selectedOccurrence === null || !container) return;
    const scrollToSelection = () => {
      const target = container.querySelector<HTMLElement>(`[data-book-occurrence="${selectedOccurrence}"]`);
      if (!target) return false;
      target.scrollIntoView({ behavior: "smooth", block: "start" });
      return true;
    };
    if (scrollToSelection()) return;
    const observer = new MutationObserver(() => {
      if (scrollToSelection()) observer.disconnect();
    });
    observer.observe(container, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [selectedOccurrence, scrollRequest, shown]);

  if (order.length === 0) {
    return <EmptyState title="Select a canvas graph with Markdown pieces" />;
  }

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div
        ref={scrollContainer}
        className="scroll-y min-h-0 flex-1 px-6 py-8"
        onClick={(event) => {
          if ((event.target as Element).closest("a")) return;
          const target = (event.target as Element).closest<HTMLElement>("[data-book-occurrence]");
          const occurrence = Number(target?.dataset.bookOccurrence);
          const path = target?.dataset.bookPath;
          if (Number.isInteger(occurrence) && path) {
            onSelectOccurrence(occurrence);
            if (!isImage(path)) void openFile(path);
          }
        }}
      >
        <article className="mx-auto min-h-full max-w-[760px] border border-border bg-card px-8 py-9 font-serif text-fg">
          <Markdown source={shown.source} segments={shown.segments} className="prose-ms text-[14px] leading-[1.75]" />
        </article>
      </div>
    </div>
  );
}
