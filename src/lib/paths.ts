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

/** Exact backend convention: `<folder>/<folder-basename>.json`. The project root has no canvas. */
export const canvasMetadataPath = (folder: string) =>
  folder ? `${folder}/${basename(folder)}.json` : null;

export const isCanvasMetadataPath = (path: string) => {
  const folder = dirname(path);
  return folder !== "" && path === canvasMetadataPath(folder);
};

export const isProjectMetadataPath = (path: string) =>
  path === "book.json" || isCanvasMetadataPath(path);

export const pathMatches = (path: string, parent: string) =>
  path === parent || path.startsWith(`${parent}/`);
