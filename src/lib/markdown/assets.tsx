import { createContext, useContext, useEffect, useRef, useState } from "react";
import { assetApi } from "@/backend";
import { classifyRef, resolveProjectRef } from "@/lib/assetRefs";
import { useNearViewport } from "./visibility";

/** Directory of the document whose Markdown is being rendered; local image references resolve against it. */
export const BaseDirContext = createContext("");

// ---- Blob URL cache for project images -------------------------------------------------------------

class Asset {
  refs = 0;
  dead = false;
  url: string | null = null;
  readonly promise: Promise<string>;
  constructor(path: string) {
    this.promise = assetApi.read(path).then((bytes) => {
      // The backend already returns a GIF as the PNG of its first frame: nothing animates.
      const type = /\.jpe?g$/i.test(path) ? "image/jpeg" : /\.webp$/i.test(path) ? "image/webp" : "image/png";
      this.url = URL.createObjectURL(new Blob([bytes], { type }));
      if (this.dead && this.refs === 0) this.revoke();
      return this.url;
    });
  }
  revoke() {
    if (this.url) URL.revokeObjectURL(this.url);
    this.url = null;
  }
}

const MAX_IDLE = 100;
const cache = new Map<string, Asset>();
const listeners = new Set<() => void>();

function acquire(path: string): Asset {
  let asset = cache.get(path);
  if (!asset) { asset = new Asset(path); cache.set(path, asset); }
  asset.refs += 1;
  return asset;
}

function release(path: string, asset: Asset) {
  asset.refs -= 1;
  if (asset.refs > 0) return;
  if (asset.dead) { asset.revoke(); return; }
  // Keep recently used images, drop the oldest unused ones.
  let idle = [...cache.entries()].filter(([, a]) => a.refs === 0);
  while (idle.length > MAX_IDLE) {
    const [oldPath, old] = idle[0]!;
    old.dead = true; old.revoke(); cache.delete(oldPath);
    idle = idle.slice(1);
  }
  void path;
}

/** The file changed (or went away): the next render loads it again. Images on screen refresh too. */
export function invalidateAsset(path: string) {
  const asset = cache.get(path);
  if (!asset) return;
  asset.dead = true;
  cache.delete(path);
  if (asset.refs === 0) asset.revoke();
  listeners.forEach((l) => l());
}

export function clearAssets() {
  for (const path of [...cache.keys()]) invalidateAsset(path);
}

function useAssetUrl(path: string | null, enabled: boolean) {
  const [state, setState] = useState<{ path: string; url?: string; failed?: boolean } | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const bump = () => setTick((n) => n + 1);
    listeners.add(bump);
    return () => { listeners.delete(bump); };
  }, []);
  useEffect(() => {
    if (!enabled || !path) return;
    const asset = acquire(path);
    let live = true;
    asset.promise.then(
      (url) => { if (live) setState({ path, url }); },
      () => { if (live) setState({ path, failed: true }); },
    );
    return () => { live = false; release(path, asset); };
  }, [path, enabled, tick]);
  return state && state.path === path ? state : null;
}

// ---- <img> ----------------------------------------------------------------------------------------

const imgClass = "my-4 max-w-full";

/** A project image, loaded through the backend when near the viewport (a GIF shows as its static first frame). */
export function ProjectImage({ path, alt, className = imgClass }: { path: string; alt: string; className?: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const near = useNearViewport(ref);
  const asset = useAssetUrl(path, near);
  if (asset?.url) return <img src={asset.url} alt={alt} decoding="async" draggable={false} className={className} />;
  return (
    <span
      ref={ref}
      role="img"
      aria-label={alt || path}
      className={`my-4 block rounded-card bg-field text-xs text-muted ${asset?.failed ? "px-3 py-2" : "h-32 animate-pulse"}`}
    >
      {asset?.failed ? `Image not found: ${path}` : null}
    </span>
  );
}

/** Markdown `<img>`: external URLs load as written; project files are read through the backend when near the viewport. */
export function MarkdownImage({ src, alt }: { src?: string; alt?: string }) {
  const baseDir = useContext(BaseDirContext);
  if (!src) return null;
  const target = classifyRef(src);
  if (target.kind === "external") return <img src={src} alt={alt ?? ""} loading="lazy" decoding="async" className={imgClass} />;
  const path = resolveProjectRef(baseDir, target.path);
  if (!path) return <img src={src} alt={alt ?? ""} className={imgClass} />;
  return <ProjectImage path={path} alt={alt ?? ""} />;
}
