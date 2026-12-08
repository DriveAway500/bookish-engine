import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { classHighlighter, highlightTree } from "@lezer/highlight";
import type { Tree } from "@lezer/common";

/** A run of code text and its token class (`""` = plain). Joined, the segments equal the original code. */
export interface Segment { text: string; cls: string }

/** Fence names that differ from the names/aliases CodeMirror knows. `null` = intentionally unhighlighted. */
const ALIASES: Record<string, string | null> = {
  sh: "shell", bash: "shell", zsh: "shell", console: "shell", shellscript: "shell",
  yml: "yaml", ts: "typescript", js: "javascript", py: "python", rs: "rust",
  jsonc: "json", json5: "json", docker: "dockerfile", cs: "c#", csharp: "c#", "c++": "c++",
  text: null, txt: null, plain: null, plaintext: null, output: null,
};

const resolved = new Map<string, LanguageDescription | null>();

/** The CodeMirror language for a fence name, or `null` (unknown → plain text). Never guesses. */
export function resolveLanguage(name: string): LanguageDescription | null {
  const key = name.trim().toLowerCase();
  if (!key) return null;
  const hit = resolved.get(key);
  if (hit !== undefined) return hit;
  const alias = key in ALIASES ? ALIASES[key] : key;
  const found = alias
    ? LanguageDescription.matchLanguageName(languages, alias, false) ?? LanguageDescription.matchFilename(languages, `x.${alias}`)
    : null;
  resolved.set(key, found);
  return found;
}

// ---- cache: unchanged code + language is never highlighted twice ----------------------------------

const MAX_CACHED_CHARS = 2_000_000;
const cache = new Map<string, Segment[]>();
let cachedChars = 0;
const cacheKey = (code: string, lang: string) => `${lang.toLowerCase()}\u0000${code}`;

export function peekHighlight(code: string, lang: string): Segment[] | undefined {
  const key = cacheKey(code, lang);
  const hit = cache.get(key);
  if (hit) { cache.delete(key); cache.set(key, hit); }
  return hit;
}

function remember(code: string, lang: string, segments: Segment[]) {
  cache.set(cacheKey(code, lang), segments);
  cachedChars += code.length;
  for (const [key, value] of cache) {
    if (cachedChars <= MAX_CACHED_CHARS) break;
    cache.delete(key);
    cachedChars -= value.reduce((n, s) => n + s.text.length, 0);
  }
}

// ---- scheduling: one block at a time, in slices that never hold the main thread ---------------------

const idle = () => new Promise<void>((resolve) => {
  const ric = (globalThis as { requestIdleCallback?: (cb: () => void, o?: { timeout: number }) => number }).requestIdleCallback;
  if (ric) ric(() => resolve(), { timeout: 200 });
  else setTimeout(resolve, 16);
});

let queue: Promise<unknown> = Promise.resolve();
const SLICE_MS = 8;

async function parseSliced(parser: { startParse: (input: string) => { advance: () => Tree | null } }, code: string, ctl: { cancelled: boolean }): Promise<Tree | null> {
  const parse = parser.startParse(code);
  for (;;) {
    const start = performance.now();
    let tree: Tree | null = null;
    while (!(tree = parse.advance())) if (performance.now() - start > SLICE_MS) break;
    if (tree) return tree;
    if (ctl.cancelled) return null;
    await idle();
  }
}

function toSegments(code: string, tree: Tree): Segment[] {
  const out: Segment[] = [];
  let pos = 0;
  highlightTree(tree, classHighlighter, (from, to, cls) => {
    if (from > pos) out.push({ text: code.slice(pos, from), cls: "" });
    out.push({ text: code.slice(from, to), cls });
    pos = to;
  });
  if (pos < code.length) out.push({ text: code.slice(pos), cls: "" });
  return out;
}

/**
 * Highlights `code` as `lang`. Resolves to `null` when the language is unknown or the request was
 * cancelled; the caller then keeps showing plain text. Language grammars are loaded on first use.
 */
export function highlightCode(code: string, lang: string, ctl: { cancelled: boolean }): Promise<Segment[] | null> {
  const cached = peekHighlight(code, lang);
  if (cached) return Promise.resolve(cached);
  const description = resolveLanguage(lang);
  if (!description) return Promise.resolve(null);
  const run = async (): Promise<Segment[] | null> => {
    if (ctl.cancelled) return null;
    try {
      const support = await description.load();
      if (ctl.cancelled) return null;
      const tree = await parseSliced(support.language.parser, code, ctl);
      if (!tree || ctl.cancelled) return null;
      const segments = toSegments(code, tree);
      remember(code, lang, segments);
      return segments;
    } catch {
      return null; // a grammar that fails to load or parse must never break the preview
    }
  };
  const result = queue.then(run, run);
  queue = result.catch(() => undefined);
  return result;
}
