import { open, save } from "@tauri-apps/plugin-dialog";

/** Native folder chooser. Returns null if cancelled. */
export async function pickFolder(title: string): Promise<string | null> {
  const r = await open({ directory: true, multiple: false, title });
  return typeof r === "string" ? r : null;
}

/** Native "save as" chooser for exports. */
export async function pickSavePath(defaultName: string, ext: string): Promise<string | null> {
  return save({ defaultPath: defaultName, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}

/** Native chooser for several files of the given kinds. Returns `[]` if cancelled. */
export async function pickFiles(title: string, filterName: string, extensions: string[]): Promise<string[]> {
  const r = await open({ multiple: true, directory: false, title, filters: [{ name: filterName, extensions }] });
  return Array.isArray(r) ? r : typeof r === "string" ? [r] : [];
}
