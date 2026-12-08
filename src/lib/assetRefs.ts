/**
 * Image references in Markdown, seen from the preview. These rules mirror
 * `assets::classify` / `assets::resolve_in_project` in the backend, which is
 * what the export uses: a leading `/` is the project root, anything else is
 * relative to the document that holds the reference.
 */

export type RefTarget = { kind: "external" } | { kind: "local"; path: string };

const SCHEME = /^[A-Za-z][A-Za-z0-9+.-]+:/;

function decode(s: string): string {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
}

/** `http:`, `data:`, `file:`... URLs, `//host/x` and `#anchors` are external and never resolved. */
export function classifyRef(dest: string): RefTarget {
  const d = dest.trim();
  if (d === "" || d.startsWith("#") || d.startsWith("//") || SCHEME.test(d)) return { kind: "external" };
  const cut = d.search(/[?#]/);
  const path = cut === -1 ? d : d.slice(0, cut);
  return path === "" ? { kind: "external" } : { kind: "local", path: decode(path) };
}

/** Project path of a local reference found in a document inside `docDir`; `null` if it leaves the project. */
export function resolveProjectRef(docDir: string, local: string): string | null {
  const ref = local.replace(/\\/g, "/");
  const parts = ref.startsWith("/") ? [] : docDir.split("/").filter(Boolean);
  for (const comp of ref.split("/")) {
    if (comp === "" || comp === ".") continue;
    if (comp === "..") {
      if (parts.pop() === undefined) return null;
    } else parts.push(comp);
  }
  return parts.length > 0 ? parts.join("/") : null;
}

/** Alt text for an image item, derived from its file name: `example-image.png` → `Example image`. */
export function imageAlt(path: string): string {
  const file = path.slice(path.lastIndexOf("/") + 1);
  const stem = file.includes(".") ? file.slice(0, file.lastIndexOf(".")) : file;
  const words = stem.replace(/[-_]/g, " ").split(/\s+/).filter(Boolean).join(" ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const escapeAlt = (alt: string) => alt.replace(/[\\[\]`*_<>&]/g, (c) => `\\${c}`);
const encodeSegment = (s: string) => encodeURIComponent(s).replace(/[()]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);

/** Markdown image line for an image item of the canvas, addressed from the project root. */
export function imageItemMarkdown(path: string): string {
  const href = "/" + path.split("/").map(encodeSegment).join("/");
  return `![${escapeAlt(imageAlt(path))}](${href})`;
}
