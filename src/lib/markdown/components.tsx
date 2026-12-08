import { Children, isValidElement, type ReactElement, type ReactNode } from "react";
import type { Components } from "react-markdown";
import { MarkdownImage } from "./assets";
import { CodeBlock } from "./CodeBlock";

function textOf(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textOf).join("");
  return "";
}

/** The fenced block: `<pre><code class="language-x">…</code></pre>` as produced by react-markdown. */
function Pre({ children }: { children?: ReactNode }) {
  const child = Children.toArray(children)[0];
  let body: ReactNode = children;
  if (isValidElement(child)) {
    const props = (child as ReactElement<{ className?: string; children?: ReactNode }>).props;
    const lang = /language-(\S+)/.exec(props.className ?? "")?.[1] ?? "";
    body = <CodeBlock code={textOf(props.children)} lang={lang} />;
  }
  return (
    <pre className="my-4 overflow-x-auto rounded-card bg-field p-3 font-mono text-[0.85em] leading-[1.6] [&_code]:bg-transparent [&_code]:p-0">
      {body}
    </pre>
  );
}

/**
 * Defined once at module level: a stable identity per element type lets React update the DOM in place
 * instead of unmounting and remounting every element each time the text changes.
 */
export const components: Components = {
  h1: ({ children }) => <h1 className="mb-3 mt-5 font-serif text-[26px] font-medium">{children}</h1>,
  h2: ({ children }) => <h2 className="mb-3 mt-5 font-serif text-[22px] font-medium">{children}</h2>,
  h3: ({ children }) => <h3 className="mb-3 mt-5 font-serif text-[18px] font-medium">{children}</h3>,
  h4: ({ children }) => <h4 className="mb-3 mt-5 font-serif text-base font-medium">{children}</h4>,
  h5: ({ children }) => <h5 className="mb-3 mt-5 font-serif text-sm font-medium">{children}</h5>,
  h6: ({ children }) => <h6 className="mb-3 mt-5 font-serif text-sm font-medium">{children}</h6>,

  p: ({ children }) => <p className="my-3">{children}</p>,

  a: ({ href, children }) => (
    <a href={href} target="_blank" rel="noopener noreferrer" className="text-accent underline underline-offset-2">
      {children}
    </a>
  ),

  blockquote: ({ children }) => (
    <blockquote className="my-4 border-l-2 border-border pl-4 italic text-muted">{children}</blockquote>
  ),

  ul: ({ children, className: c }) => (
    <ul className={c?.includes("contains-task-list") ? "my-3 space-y-1" : "my-3 list-disc space-y-1 pl-6"}>{children}</ul>
  ),
  ol: ({ children }) => <ol className="my-3 list-decimal space-y-1 pl-6">{children}</ol>,
  li: ({ children, className: c }) => (
    <li className={c?.includes("task-list-item") ? "list-none [&>input]:mr-2" : undefined}>{children}</li>
  ),

  hr: () => <hr className="my-6 border-border" />,

  pre: Pre,
  code: ({ children, className: c }) => (
    <code className={`rounded bg-field px-1 font-mono text-[0.85em] ${c ?? ""}`}>{children}</code>
  ),

  table: ({ children }) => (
    <div className="my-4 overflow-x-auto">
      <table className="w-full border-collapse text-[0.95em]">{children}</table>
    </div>
  ),
  th: ({ children, style }) => (
    <th style={style} className="border border-border bg-field px-3 py-1.5 text-left font-semibold">{children}</th>
  ),
  td: ({ children, style }) => (
    <td style={style} className="border border-border px-3 py-1.5">{children}</td>
  ),

  img: MarkdownImage,
};
