import { Markdown } from "@/lib/markdown";

export function MarkdownPreview({ source }: { source: string }) {
  return (
    <div className="scroll-y h-full px-7 pb-24 pt-2">
      <Markdown source={source} className="prose-ms font-serif text-[17px] leading-[1.85] [&_h1]:text-[28px]" />
    </div>
  );
}
