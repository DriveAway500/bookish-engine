import { memo, type ReactNode } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

const remarkPlugins = [remarkGfm];

type Props = { source: string; skipFirstH1?: boolean; className?: string };

function MarkdownImpl({ source, skipFirstH1 = false, className }: Props) {
  // Recriado a cada render, então o contador do primeiro H1 sempre começa do zero.
  let h1Skipped = !skipFirstH1;

  const components: Components = {
    h1: ({ children }) => {
      if (!h1Skipped) { h1Skipped = true; return null; }
      return <h1 className="mb-3 mt-5 font-serif text-[26px] font-medium">{children}</h1>;
    },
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

    pre: ({ children }) => (
      <pre className="my-4 overflow-x-auto rounded-card bg-field p-3 font-mono text-[0.85em] leading-[1.6] [&_code]:bg-transparent [&_code]:p-0">
        {children}
      </pre>
    ),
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

    img: ({ src, alt }): ReactNode => (
      <img src={src} alt={alt ?? ""} loading="lazy" className="my-4 max-w-full" />
    ),
  };

  return (
    <div className={className}>
      <ReactMarkdown remarkPlugins={remarkPlugins} components={components}>
        {source}
      </ReactMarkdown>
    </div>
  );
}

export const Markdown = memo(MarkdownImpl);