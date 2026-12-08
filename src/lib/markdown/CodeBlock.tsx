import { memo, useEffect, useRef, useState } from "react";
import { highlightCode, peekHighlight, type Segment } from "./highlight";
import { useNearViewport } from "./visibility";

const DEBOUNCE_MS = 120;

/**
 * The text of a fenced block, highlighted by its declared language. The code is rendered as plain text at
 * once and coloured later, only when near the viewport and only when it changed, so highlighting can never
 * delay typing or scrolling. The text itself (selection, copy) is identical either way.
 */
export const CodeBlock = memo(function CodeBlock({ code, lang }: { code: string; lang: string }) {
  const ref = useRef<HTMLElement>(null);
  const near = useNearViewport(ref);
  const key = `${lang}\u0000${code}`;
  const [done, setDone] = useState<{ key: string; segments: Segment[] } | null>(null);

  useEffect(() => {
    if (!near || !lang) return;
    const cached = peekHighlight(code, lang);
    if (cached) { setDone({ key, segments: cached }); return; }
    const ctl = { cancelled: false };
    // Typing inside a block restarts this timer instead of highlighting every keystroke.
    const timer = setTimeout(() => {
      void highlightCode(code, lang, ctl).then((segments) => {
        if (segments && !ctl.cancelled) setDone({ key, segments });
      });
    }, DEBOUNCE_MS);
    return () => { ctl.cancelled = true; clearTimeout(timer); };
  }, [near, code, lang, key]);

  // Only a result for exactly this code and language may be shown; anything older is stale.
  const segments = done?.key === key ? done.segments : peekHighlight(code, lang);
  return (
    <code ref={ref} className={lang ? `language-${lang}` : undefined}>
      {segments ? segments.map((s, i) => (s.cls ? <span key={i} className={s.cls}>{s.text}</span> : s.text)) : code}
    </code>
  );
});
