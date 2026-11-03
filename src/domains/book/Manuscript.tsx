import { useMemo } from "react";
import { ArrowUpRight, Eye } from "lucide-react";
import { useBookStore, useEditorStore, useProjectStore } from "@/state";
import { useOpenFile } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { EmptyState, Eyebrow } from "@/shared/ui/misc";
import { FilePicker } from "@/shared/layout/FilePicker";
import { Markdown, parseBlocks } from "@/lib/markdown";
import { basename } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { useState } from "react";

const isFront = (p: string) => /(^|\/)front-matter\//.test(p);

export function Manuscript() {
  const order = useBookStore((s) => s.readingOrder);
  const docs = useBookStore((s) => s.docs);
  const numberChapters = useBookStore((s) => s.numberChapters);
  const includeToc = useBookStore((s) => s.includeToc);
  const readingView = useBookStore((s) => s.readingView);
  const origins = useBookStore((s) => s.originLabels);
  const projectName = useProjectStore((s) => s.info?.name ?? "Untitled");
  const author = useProjectStore((s) => s.author?.name);
  const activePath = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path ?? null);
  const openFile = useOpenFile();
  const [picker, setPicker] = useState(false);

  const model = useMemo(() => {
    const titleP = order.find((p) => isFront(p) && basename(p) === "title.md");
    const dedP = order.find((p) => isFront(p) && basename(p) === "dedication.md");
    const titleText = titleP && docs[titleP] ? docs[titleP].title : projectName;
    const dedText = dedP && docs[dedP] ? parseBlocks(docs[dedP].text).find((b) => b.kind !== "h")?.text : undefined;
    let n = 0;
    const sections = order.map((p, i) => ({ p, i })).filter(({ p }) => p !== titleP && p !== dedP).map(({ p, i }) => {
      const numbered = !/^interlude/i.test(basename(p)) && !isFront(p);
      if (numbered) n += 1;
      return { path: p, index: i + 1, num: numbered ? n : null };
    });
    return { titleText, dedText, sections };
  }, [order, docs, projectName]);

  if (order.length === 0) {
    return (
      <>
        <EmptyState title="Select files to compose the manuscript" action={<Button variant="primary" onClick={() => setPicker(true)}>+ Add files</Button>} />
        <FilePicker open={picker} onOpenChange={setPicker} markdownOnly exclude={order} title="Add a file to the manuscript" onPick={(p) => useBookStore.getState().addFile(p)} />
      </>
    );
  }

  const labelOf = (path: string, num: number | null) => (numberChapters && num ? `${num}. ` : "") + (docs[path]?.title ?? basename(path));
  const half = Math.ceil(model.sections.length / 2);

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="flex h-10 shrink-0 items-center justify-between px-6">
        <Eyebrow>Manuscript</Eyebrow>
        <button onClick={() => useBookStore.getState().toggleOriginLabels()} className="flex items-center gap-1.5 text-[11px] text-muted hover:text-fg" aria-pressed={origins}>
          <Eye size={12} /> {readingView ? "Reading view" : "Annotated view"} · Origins {origins && !readingView ? "visible" : "hidden"}
        </button>
      </div>
      <div className="scroll-y min-h-0 flex-1 px-6 pb-10">
        <article className="mx-auto max-w-[640px] border border-border bg-card px-8 py-9 font-serif text-fg">
          <header className="text-center">
            <h1 className="text-[36px] font-medium leading-tight">{model.titleText}</h1>
            {author && <p className="mt-2 font-sans text-[11px] uppercase tracking-[0.2em] text-muted">{author}</p>}
            {model.dedText && <p className="mt-3 text-[13px] italic text-muted">{model.dedText}</p>}
          </header>

          {includeToc && (
            <nav className="mt-6 border-y border-border py-4" aria-label="Contents">
              <p className="mb-2 font-sans text-[10px] uppercase tracking-[0.14em] text-muted">Contents</p>
              <ol className="grid grid-cols-2 gap-x-8 gap-y-1.5 text-[12.5px]">
                {model.sections.map((s, i) => (
                  <li key={s.path} style={{ order: i < half ? i * 2 : (i - half) * 2 + 1 }}>
                    <button onClick={() => document.getElementById(`ms-${s.path}`)?.scrollIntoView({ behavior: "smooth", block: "start" })} className="flex w-full gap-3 text-left hover:text-accent">
                      <span className="w-4 shrink-0 font-sans text-[10px] text-faint">{s.num ? String(s.num).padStart(2, "0") : "—"}</span>
                      <span className="truncate">{docs[s.path]?.title ?? basename(s.path)}</span>
                    </button>
                  </li>
                ))}
              </ol>
            </nav>
          )}

          <div className="mt-6 space-y-8">
            {model.sections.map((s) => {
              const active = activePath === s.path;
              return (
                <section key={s.path} id={`ms-${s.path}`}>
                  <div
                    onClick={() => void openFile(s.path)}
                    role="button"
                    tabIndex={0}
                    onKeyDown={(e) => e.key === "Enter" && void openFile(s.path)}
                    className={cn("-mx-4 cursor-pointer border-l-2 px-4 py-3 transition-colors duration-150", active ? "border-accent bg-soft" : "border-transparent hover:bg-hover")}
                  >
                    {origins && !readingView && (
                      <p className="mb-2 flex items-center gap-2 font-sans text-[10px] text-muted">
                        <span className="font-mono text-faint">{String(s.index).padStart(2, "0")}</span>
                        <span>{s.path}</span>
                        <span className="text-faint">· {docs[s.path]?.words ?? 0} words</span>
                      </p>
                    )}
                    <h2 className="mb-3 text-[24px] font-medium">{labelOf(s.path, s.num)}</h2>
                    <Markdown source={docs[s.path]?.text ?? ""} skipFirstH1 className="prose-ms text-[14px] leading-[1.75]" />
                  </div>
                  {!readingView && origins && (
                    <div className="mt-3 flex items-center gap-3 font-sans text-[10px] text-faint">
                      <span className="h-px flex-1 bg-border" />
                      <button onClick={() => void openFile(s.path)} className="flex items-center gap-1 hover:text-fg">end of {s.path} <ArrowUpRight size={10} /></button>
                      <span className="h-px flex-1 bg-border" />
                    </div>
                  )}
                </section>
              );
            })}
          </div>
        </article>
      </div>
    </div>
  );
}
