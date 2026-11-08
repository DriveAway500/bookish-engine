import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";

const abs = (root: string, rel: string) => `${root.replace(/\/+$/, "")}/${rel}`;

export const openExternal = (root: string, rel: string) => openPath(abs(root, rel));
export const revealInFileManager = (root: string, rel = "") => revealItemInDir(rel ? abs(root, rel) : root);
/** Reveals an absolute path, including sibling folders created by parallel checkout. */
export const revealPath = (path: string) => revealItemInDir(path);
