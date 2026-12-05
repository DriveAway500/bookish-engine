export const basename = (p: string) => p.slice(p.lastIndexOf("/") + 1);
export const dirname = (p: string) => (p.includes("/") ? p.slice(0, p.lastIndexOf("/")) : "");
export const join = (...parts: string[]) => parts.filter(Boolean).join("/").replace(/\/+/g, "/");
export const isMarkdown = (p: string) => /\.md$/i.test(p);
export const isHidden = (p: string) => p.split("/").some((s) => s.startsWith("."));
export const stripExt = (p: string) => p.replace(/\.[^./]+$/, "");
export const segments = (p: string) => p.split("/").filter(Boolean);
export const isInside = (path: string, folder: string) => (folder === "" ? true : path.startsWith(folder + "/"));
export const isDirectChild = (path: string, folder: string) => dirname(path) === folder;

/** Breadcrumb like `MANUSCRIPT / ACT-1 / CHAPTER-1.MD`. */
export const breadcrumbOf = (p: string) => segments(p).join(" / ").toUpperCase();

/** Returns a path inside `folder` that does not collide with `existing`. */
export function uniqueName(folder: string, base: string, ext: string, existing: Set<string>): string {
  let i = 1;
  let candidate = join(folder, `${base}${ext}`);
  while (existing.has(candidate)) { i += 1; candidate = join(folder, `${base}-${i}${ext}`); }
  return candidate;
}

/** Hidden folder at the project root where the app keeps its own files. */
export const APP_DIR = ".mosaicplus";
export const BOOK_FILE = `${APP_DIR}/book.json`;

/** Backend convention: `.mosaicplus/canvases/<folder>/.canvas.json`; the project root (`""`) has one too. */
export const canvasFilePath = (folder: string) =>
  folder ? `${APP_DIR}/canvases/${folder}/.canvas.json` : `${APP_DIR}/canvases/.canvas.json`;

export const isAppPath = (path: string) => path === APP_DIR || path.startsWith(`${APP_DIR}/`);

/** Folders that can be shown as a canvas: the project root plus every visible folder holding Markdown. */
export function canvasFolders(tree: { kind: string; path: string }[]): string[] {
  const markdown = tree.filter((e) => e.kind === "File" && isMarkdown(e.path) && !isHidden(e.path)).map((e) => e.path);
  const dirs = tree
    .filter((e) => e.kind === "Dir" && !isHidden(e.path) && markdown.some((m) => m.startsWith(`${e.path}/`)))
    .map((e) => e.path)
    .sort((a, b) => a.localeCompare(b));
  return markdown.length > 0 ? ["", ...dirs] : dirs;
}

export const pathMatches = (path: string, parent: string) =>
  path === parent || path.startsWith(`${parent}/`);
