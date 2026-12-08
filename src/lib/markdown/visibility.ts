import { useEffect, useState, type RefObject } from "react";

type Entry = { cb: () => void };
const watchers = new Map<Element, Entry>();
let observer: IntersectionObserver | null = null;

function shared(): IntersectionObserver | null {
  if (typeof IntersectionObserver === "undefined") return null;
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const w = watchers.get(e.target);
        if (w) { watchers.delete(e.target); observer?.unobserve(e.target); w.cb(); }
      }
    },
    { rootMargin: "600px 0px" },
  );
  return observer;
}

/** `true` once the element has been within ~600px of the viewport. Sticky: it never turns back to `false`. */
export function useNearViewport(ref: RefObject<Element | null>): boolean {
  const [near, setNear] = useState(() => typeof IntersectionObserver === "undefined");
  useEffect(() => {
    const el = ref.current;
    const io = shared();
    if (near || !el || !io) return;
    watchers.set(el, { cb: () => setNear(true) });
    io.observe(el);
    return () => { watchers.delete(el); io.unobserve(el); };
  }, [near, ref]);
  return near;
}
