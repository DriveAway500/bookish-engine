import { Fragment, type ReactNode } from "react";

/** Minimal, safe inline renderer: **bold**, *italic*, `code`. Returns React nodes (no HTML injection). */
export function renderInline(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const re = /(\*\*[^*]+\*\*|\*[^*]+\*|_[^_]+_|`[^`]+`)/g;
  let last = 0, i = 0, m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m.index > last) nodes.push(text.slice(last, m.index));
    const t = m[0];
    if (t.startsWith("**")) nodes.push(<strong key={i++}>{t.slice(2, -2)}</strong>);
    else if (t.startsWith("`")) nodes.push(<code key={i++} className="rounded bg-field px-1 font-mono text-[0.85em]">{t.slice(1, -1)}</code>);
    else nodes.push(<em key={i++}>{t.slice(1, -1)}</em>);
    last = m.index + t.length;
  }
  if (last < text.length) nodes.push(text.slice(last));
  return nodes;
}

export type Block =
  | { kind: "h"; level: number; text: string }
  | { kind: "p"; text: string }
  | { kind: "quote"; text: string };

export function parseBlocks(md: string): Block[] {
  return md.split(/\n{2,}/).map((chunk) => chunk.trim()).filter(Boolean).map((chunk): Block => {
    const h = chunk.match(/^(#{1,6})\s+(.*)$/);
    if (h) return { kind: "h", level: h[1].length, text: h[2] };
    if (chunk.startsWith(">")) return { kind: "quote", text: chunk.replace(/^>\s?/gm, "") };
    return { kind: "p", text: chunk.replace(/\n/g, " ") };
  });
}

export function Markdown({ source, skipFirstH1 = false, className }: { source: string; skipFirstH1?: boolean; className?: string }) {
  const blocks = parseBlocks(source);
  let skipped = !skipFirstH1;
  return (
    <div className={className}>
      {blocks.map((b, i) => {
        if (b.kind === "h") {
          if (!skipped && b.level === 1) { skipped = true; return <Fragment key={i} />; }
          const size = ["", "text-[26px]", "text-[22px]", "text-[18px]", "text-base", "text-sm", "text-sm"][b.level];
          return <p key={i} className={`font-serif font-medium ${size} mb-3 mt-5`}>{renderInline(b.text)}</p>;
        }
        if (b.kind === "quote") return <p key={i} className="italic text-muted">{renderInline(b.text)}</p>;
        return <p key={i}>{renderInline(b.text)}</p>;
      })}
    </div>
  );
}
