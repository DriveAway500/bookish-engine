import { useMemo } from "react";
import { useBookStore } from "@/state";
import { EmptyState } from "@/shared/ui/misc";
import { Markdown, usePreviewValue, type SourceSegment } from "@/lib/markdown";
import { imageItemMarkdown } from "@/lib/assetRefs";
import { dirname, isImage } from "@/lib/paths";

interface Snapshot { source: string; segments: SourceSegment[] }

export function Manuscript() {
  const order = useBookStore((s) => s.readingOrder);
  const docs = useBookStore((s) => s.docs);

  // Treat every occurrence in reading order as part of one continuous Markdown file; an image item is
  // an ordinary Markdown image in its place in the sequence. Only trim boundary newlines; leading spaces
  // inside content can be meaningful Markdown. `segments` records where each document starts, so its
  // relative image references resolve against its own folder.
  const snapshot = useMemo<Snapshot>(() => {
    const parts: { text: string; baseDir: string }[] = [];
    for (const path of order) {
      if (isImage(path)) { parts.push({ text: imageItemMarkdown(path), baseDir: "" }); continue; }
      const text = docs[path]?.text ?? "";
      if (text.trim().length === 0) continue;
      parts.push({ text: text.replace(/^(?:\r?\n)+|(?:\r?\n)+$/g, ""), baseDir: dirname(path) });
    }
    const segments: SourceSegment[] = [];
    let offset = 0;
    for (const part of parts) {
      segments.push({ start: offset, baseDir: part.baseDir });
      offset += part.text.length + 2;
    }
    return { source: parts.map((p) => p.text).join("\n\n"), segments };
  }, [order, docs]);

  const shown = usePreviewValue(snapshot, snapshot.source.length);

  if (order.length === 0) {
    return <EmptyState title="Select a canvas graph with Markdown pieces" />;
  }

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="scroll-y min-h-0 flex-1 px-6 py-8">
        <article className="mx-auto min-h-full max-w-[760px] border border-border bg-card px-8 py-9 font-serif text-fg">
          <Markdown source={shown.source} segments={shown.segments} className="prose-ms text-[14px] leading-[1.75]" />
        </article>
      </div>
    </div>
  );
}
