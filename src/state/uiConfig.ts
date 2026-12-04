import { create } from "zustand";
import { devtools, persist } from "zustand/middleware";
import { z } from "zod";
import { pathMatches } from "@/lib/paths";

export type Domain = "versions" | "structure" | "book";
export type Theme = "light" | "dark" | "system";

const settingsSchema = z.object({
  authorName: z.string().default(""),
  authorEmail: z.string().default(""),
  advancedMode: z.boolean().default(false),
});
export type Settings = z.infer<typeof settingsSchema>;

/** Validates whatever is in localStorage; anything malformed falls back to defaults. */
const persistedSchema = z.object({
  domain: z.enum(["versions", "structure", "book"]).default("structure"),
  theme: z.enum(["light", "dark", "system"]).default("system"),
  editorWidth: z.number().min(300).default(480),
  panelWidths: z.record(z.string(), z.array(z.number())).default({}),
  settings: settingsSchema.prefault({}),
  lastProjectPath: z.string().nullable().default(null),
  /** Piece colors and arrow styles have no field in the backend CanvasMeta (v1), so they live here. */
  pieceColors: z.record(z.string(), z.string()).default({}),
  connStyles: z.record(z.string(), z.object({ dashed: z.boolean(), straight: z.boolean() })).default({}),
});

export interface ConnStyle { dashed: boolean; straight: boolean }

interface UiConfigState {
  domain: Domain;
  theme: Theme;
  editorVisible: boolean;
  editorMaximized: boolean;
  /** Pixels. */
  editorWidth: number;
  panelWidths: Record<string, number[]>;
  settings: Settings;
  lastProjectPath: string | null;
  pieceColors: Record<string, string>;
  connStyles: Record<string, ConnStyle>;
  setDomain: (d: Domain) => void;
  setTheme: (t: Theme) => void;
  setEditorVisible: (v: boolean) => void;
  setEditorMaximized: (v: boolean) => void;
  setEditorWidth: (w: number) => void;
  setPanelWidth: (key: string, sizes: number[]) => void;
  updateSettings: (patch: Partial<Settings>) => void;
  setLastProject: (p: string | null) => void;
  setPieceColor: (key: string, color: string | null) => void;
  setConnStyle: (key: string, patch: Partial<ConnStyle>) => void;
  renamePaths: (from: string, to: string) => void;
  removePaths: (path: string) => void;
}

export const useUiConfigStore = create<UiConfigState>()(
  devtools(
    persist(
      (set) => ({
        domain: "structure",
        theme: "system",
        editorVisible: false,
        editorMaximized: false,
        editorWidth: 480,
        panelWidths: {},
        settings: { authorName: "", authorEmail: "", advancedMode: false },
        lastProjectPath: null,
        pieceColors: {},
        connStyles: {},
        setDomain: (domain) => set({ domain }),
        setTheme: (theme) => set({ theme }),
        setEditorVisible: (editorVisible) => set(editorVisible ? { editorVisible } : { editorVisible, editorMaximized: false }),
        setEditorMaximized: (editorMaximized) => set({ editorMaximized }),
        setEditorWidth: (editorWidth) => set({ editorWidth: Math.max(300, Math.round(editorWidth)) }),
        setPanelWidth: (key, sizes) => set((s) => ({ panelWidths: { ...s.panelWidths, [key]: sizes } })),
        updateSettings: (patch) => set((s) => ({ settings: { ...s.settings, ...patch } })),
        setLastProject: (lastProjectPath) => set({ lastProjectPath }),
        setPieceColor: (key, color) =>
          set((s) => {
            const next = { ...s.pieceColors };
            if (color) next[key] = color; else delete next[key];
            return { pieceColors: next };
          }),
        setConnStyle: (key, patch) =>
          set((s) => ({ connStyles: { ...s.connStyles, [key]: { dashed: s.connStyles[key]?.dashed ?? false, straight: s.connStyles[key]?.straight ?? false, ...patch } } })),
        renamePaths: (from, to) => set((s) => {
          const pieceColors: Record<string, string> = {};
          for (const [key, value] of Object.entries(s.pieceColors)) {
            pieceColors[pathMatches(key, from) ? `${to}${key.slice(from.length)}` : key] = value;
          }
          const connStyles: Record<string, ConnStyle> = {};
          for (const [key, value] of Object.entries(s.connStyles)) {
            const movedKey = key.startsWith(`${from}:`) ? `${to}${key.slice(from.length)}` : key;
            connStyles[movedKey] = value;
          }
          return { pieceColors, connStyles };
        }),
        removePaths: (path) => set((s) => {
          const pieceColors = Object.fromEntries(Object.entries(s.pieceColors).filter(([key]) => !pathMatches(key, path)));
          const connStyles = Object.fromEntries(Object.entries(s.connStyles).filter(([key]) => !key.startsWith(`${path}:`)));
          return { pieceColors, connStyles };
        }),
      }),
      {
        name: "mosaicplus.ui",
        version: 1,
        partialize: (s) => ({
          domain: s.domain, theme: s.theme, editorWidth: s.editorWidth, panelWidths: s.panelWidths,
          settings: s.settings, lastProjectPath: s.lastProjectPath, pieceColors: s.pieceColors, connStyles: s.connStyles,
        }),
        merge: (persisted, current) => {
          const parsed = persistedSchema.safeParse(persisted);
          return parsed.success ? { ...current, ...parsed.data } : current;
        },
      },
    ),
    { name: "uiConfig" },
  ),
);
