import { memo } from "react";
import { Markdown, usePreviewSource } from "@/lib/markdown";

/** `baseDir`: folder of the previewed document, so its relative image references resolve. */
export const MarkdownPreview = memo(function MarkdownPreview({ source, baseDir = "" }: { source: string; baseDir?: string }) {
  const shown = usePreviewSource(source);
  return (
    <div className="scroll-y h-full px-7 pb-24 pt-2">
      <Markdown source={shown} baseDir={baseDir} className="prose-ms font-serif text-[17px] leading-[1.85] [&_h1]:text-[28px]" />
    </div>
  );
});
