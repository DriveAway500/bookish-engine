import { scanBlocks, type Block } from "./chunks";

/** `undefined` = this request was superseded by a newer one from the same owner: ignore it. */
type Result = Block[] | null | undefined;
interface Job { owner: object; source: string; resolve: (r: Result) => void }

let worker: Worker | null | undefined;
let busy: { id: number; job: Job } | null = null;
let nextId = 1;
const waiting = new Map<object, Job>();

function getWorker(): Worker | null {
  if (worker !== undefined) return worker;
  try {
    worker = new Worker(new URL("./chunks.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (e: MessageEvent<{ id: number; blocks: Int32Array | null }>) => {
      const current = busy;
      busy = null;
      if (current && current.id === e.data.id) {
        const flat = e.data.blocks;
        if (!flat) current.job.resolve(null);
        else {
          const blocks: Block[] = [];
          for (let i = 0; i < flat.length; i += 3) blocks.push({ start: flat[i]!, end: flat[i + 1]!, def: flat[i + 2] === 1 });
          current.job.resolve(blocks);
        }
      }
      pump();
    };
    worker.onerror = () => { worker = null; const j = busy?.job; busy = null; j?.resolve(undefined); waiting.forEach((w) => w.resolve(scanBlocks(w.source))); waiting.clear(); };
  } catch {
    worker = null;
  }
  return worker;
}

function pump() {
  if (busy) return;
  const next = waiting.entries().next();
  if (next.done) return;
  const [owner, job] = next.value;
  waiting.delete(owner);
  const w = getWorker();
  if (!w) { job.resolve(scanBlocks(job.source)); pump(); return; }
  busy = { id: nextId++, job };
  w.postMessage({ id: busy.id, source: job.source });
}

/**
 * Block boundaries of `source`, computed off the main thread. Per `owner` only the newest request is
 * answered: an outdated result can never replace a newer one. Falls back to the main thread if workers fail.
 */
export function requestBlocks(owner: object, source: string): Promise<Result> {
  return new Promise((resolve) => {
    waiting.get(owner)?.resolve(undefined);
    waiting.set(owner, { owner, source, resolve });
    if (busy?.job.owner === owner) busy.job.resolve(undefined); // its answer would be stale
    pump();
  });
}
