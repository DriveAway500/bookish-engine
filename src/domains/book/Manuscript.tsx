import { useMemo } from "react";
import { useBookStore } from "@/state";
import { EmptyState } from "@/shared/ui/misc";
import { Markdown } from "@/lib/markdown";

export function Manuscript() {
  const order = useBookStore((s) => s.readingOrder);
  const docs = useBookStore((s) => s.docs);

  // Treat every occurrence in reading order as part of one continuous Markdown file.
  // Only trim boundary newlines; leading spaces inside content can be meaningful Markdown.
  const source = useMemo(() => order
    .map((path) => docs[path]?.text ?? "")
    .filter((text) => text.trim().length > 0)
    .map((text) => text.replace(/^(?:\r?\n)+|(?:\r?\n)+$/g, ""))
    .join("\n\n"), [order, docs]);

  if (order.length === 0) {
    return <EmptyState title="Select a canvas graph with Markdown pieces" />;
  }

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="scroll-y min-h-0 flex-1 px-6 py-8">
        <article className="mx-auto min-h-full max-w-[760px] border border-border bg-card px-8 py-9 font-serif text-fg">
          <Markdown source={source} className="prose-ms text-[14px] leading-[1.75]" />
        </article>
      </div>
    </div>
  );
}
