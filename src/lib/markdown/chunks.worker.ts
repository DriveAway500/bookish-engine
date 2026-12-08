/// <reference lib="webworker" />
import { scanBlocks } from "./chunks";

// Block boundaries are found here so typing never waits for a parse of the whole document.
self.onmessage = (e: MessageEvent<{ id: number; source: string }>) => {
  const { id, source } = e.data;
  const blocks = scanBlocks(source);
  if (!blocks) { (self as unknown as Worker).postMessage({ id, blocks: null }); return; }
  const flat = new Int32Array(blocks.length * 3);
  blocks.forEach((b, i) => { flat[i * 3] = b.start; flat[i * 3 + 1] = b.end; flat[i * 3 + 2] = b.def ? 1 : 0; });
  (self as unknown as Worker).postMessage({ id, blocks: flat }, [flat.buffer]);
};
