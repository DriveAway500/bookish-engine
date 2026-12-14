import { Children, isValidElement, type ReactElement, type ReactNode } from "react";
import type { Components } from "react-markdown";
import { MarkdownImage } from "./assets";
import { CodeBlock } from "./CodeBlock";

function textOf(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textOf).join("");
  return "";
}

type SourceMarkerProps = {
  "data-book-occurrence"?: number;
  "data-book-path"?: string;
};

function sourceMarker(props: object) {
  const marker = props as SourceMarkerProps;
  return {
    "data-book-occurrence": marker["data-book-occurrence"],
    "data-book-path": marker["data-book-path"],
  };
}

/** The fenced block: `<pre><code class="language-x">…</code></pre>` as produced by react-markdown. */
function Pre({ children, ...props }: { children?: ReactNode } & SourceMarkerProps) {
  const child = Children.toArray(children)[0];
  let body: ReactNode = children;
  if (isValidElement(child)) {
    const props = (child as ReactElement<{ className?: string; children?: ReactNode }>).props;
    const lang = /language-(\S+)/.exec(props.className ?? "")?.[1] ?? "";
    body = <CodeBlock code={textOf(props.children)} lang={lang} />;
  }
  return (
    <pre {...sourceMarker(props)} className="my-4 overflow-x-auto rounded-card bg-field p-3 font-mono text-[0.85em] leading-[1.6] [&_code]:bg-transparent [&_code]:p-0">
      {body}
    </pre>
  );
}

/**
 * Defined once at module level: a stable identity per element type lets React update the DOM in place
 * instead of unmounting and remounting every element each time the text changes.
 */
export const components: Components = {
  h1: ({ children, ...props }) => <h1 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-[26px] font-medium">{children}</h1>,
  h2: ({ children, ...props }) => <h2 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-[22px] font-medium">{children}</h2>,
  h3: ({ children, ...props }) => <h3 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-[18px] font-medium">{children}</h3>,
  h4: ({ children, ...props }) => <h4 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-base font-medium">{children}</h4>,
  h5: ({ children, ...props }) => <h5 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-sm font-medium">{children}</h5>,
  h6: ({ children, ...props }) => <h6 {...sourceMarker(props)} className="mb-3 mt-5 font-serif text-sm font-medium">{children}</h6>,

  p: ({ children, ...props }) => <p {...sourceMarker(props)} className="my-3">{children}</p>,

  a: ({ href, children, ...props }) => (
    <a {...sourceMarker(props)} href={href} target="_blank" rel="noopener noreferrer" className="text-accent underline underline-offset-2">
      {children}
    </a>
  ),

  blockquote: ({ children, ...props }) => (
    <blockquote {...sourceMarker(props)} className="my-4 border-l-2 border-border pl-4 italic text-muted">{children}</blockquote>
  ),

  ul: ({ children, className: c, ...props }) => (
    <ul {...sourceMarker(props)} className={c?.includes("contains-task-list") ? "my-3 space-y-1" : "my-3 list-disc space-y-1 pl-6"}>{children}</ul>
  ),
  ol: ({ children, ...props }) => <ol {...sourceMarker(props)} className="my-3 list-decimal space-y-1 pl-6">{children}</ol>,
  li: ({ children, className: c, ...props }) => (
    <li {...sourceMarker(props)} className={c?.includes("task-list-item") ? "list-none [&>input]:mr-2" : undefined}>{children}</li>
  ),

  hr: (props) => <hr {...sourceMarker(props)} className="my-6 border-border" />,

  pre: Pre,
  code: ({ children, className: c, ...props }) => (
    <code {...sourceMarker(props)} className={`rounded bg-field px-1 font-mono text-[0.85em] ${c ?? ""}`}>{children}</code>
  ),

  table: ({ children, ...props }) => (
    <div {...sourceMarker(props)} className="my-4 overflow-x-auto">
      <table className="w-full border-collapse text-[0.95em]">{children}</table>
    </div>
  ),
  th: ({ children, style, ...props }) => (
    <th {...sourceMarker(props)} style={style} className="border border-border bg-field px-3 py-1.5 text-left font-semibold">{children}</th>
  ),
  td: ({ children, style, ...props }) => (
    <td {...sourceMarker(props)} style={style} className="border border-border px-3 py-1.5">{children}</td>
  ),

  img: MarkdownImage,
};
