export function countWords(text: string): number {
  const m = text.match(/[\p{L}\p{N}'’-]+/gu);
  return m ? m.length : 0;
}

/** First markdown heading, or first non-empty line. */
export function titleOf(text: string, fallback: string): string {
  const h = text.match(/^#{1,6}\s+(.+?)\s*$/m);
  if (h) return h[1];
  const line = text.split("\n").find((l) => l.trim());
  return line ? line.trim().slice(0, 80) : fallback;
}

/** Short preview of the body (headings stripped). */
export function excerptOf(text: string, max = 220): string {
  const body = text.replace(/^#{1,6}\s+.*$/gm, "").replace(/^>\s?/gm, "").replace(/[*_`]/g, "").replace(/\s+/g, " ").trim();
  return body.length > max ? body.slice(0, max).trimEnd() + "…" : body;
}
