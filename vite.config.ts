import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;

// The Markdown block scan runs in a Web Worker, which has no `document`: use the DOM-free build of
// the entity decoder there (the default browser build creates an element to decode entities).
const workerEntities = {
  name: "worker-entity-decoder",
  enforce: "pre" as const,
  resolveId(id: string) {
    if (id === "decode-named-character-reference") {
      return path.resolve(__dirname, "node_modules/decode-named-character-reference/index.js");
    }
    return null;
  },
};

export default defineConfig(() => ({
  plugins: [react()],
  resolve: { alias: { "@": path.resolve(__dirname, "src") } },
  worker: { format: "es" as const, plugins: () => [workerEntities] },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: { target: "es2022", sourcemap: false },
}));