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
