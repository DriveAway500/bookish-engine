import type { ReactNode } from "react";
import { useUiConfigStore, type Theme } from "@/state";

export type SettingType = "boolean" | "number" | "slider" | "select" | "segmented" | "color" | "path" | "custom";
export type SettingValue = string | number | boolean | null;

export interface SettingOption {
  value: SettingValue;
  label: string;
}

export interface SettingDefinition {
  id: string;
  category: string;
  subcategory?: string;
  group?: string;
  label: string;
  description?: string;
  type: SettingType;
  default: SettingValue;
  options?: readonly SettingOption[];
  keywords?: readonly string[];
  min?: number;
  max?: number;
  step?: number;
  get: () => SettingValue;
  set: (value: SettingValue) => void;
  customControl?: (value: SettingValue, onChange: (value: SettingValue) => void) => ReactNode;
}

/**
 * The registry is the source of truth for navigation, pages, groups, and search.
 * Bindings delegate to the application's existing persisted preference store.
 */
export const SETTINGS_REGISTRY: readonly SettingDefinition[] = [
  {
    id: "appearance.color-theme",
    category: "Appearance",
    subcategory: "Theme",
    group: "General",
    label: "Color theme",
    description: "Choose the interface appearance, or follow your operating system preference.",
    type: "select",
    default: "system",
    options: [
      { value: "system", label: "Use system setting" },
      { value: "light", label: "Light" },
      { value: "dark", label: "Dark" },
    ],
    keywords: ["appearance", "dark mode", "light mode", "colors", "interface"],
    get: () => useUiConfigStore.getState().theme,
    set: (value) => useUiConfigStore.getState().setTheme(value as Theme),
  },
];

export interface SettingsPageDefinition {
  id: string;
  category: string;
  subcategory?: string;
  title: string;
  settings: SettingDefinition[];
  custom?: "git";
  keywords?: readonly string[];
}

export const CUSTOM_SETTINGS_PAGES: readonly SettingsPageDefinition[] = [
  {
    id: settingsPageId("Version Control", "Git"),
    category: "Version Control",
    subcategory: "Git",
    title: "Git",
    settings: [],
    custom: "git",
    keywords: ["repository", "remote", "origin", "push", "pull", "commit", "author"],
  },
];

export function settingsPageId(category: string, subcategory?: string): string {
  const key = (value: string) => value.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  return subcategory ? `${key(category)}/${key(subcategory)}` : key(category);
}

export function settingsNavDomId(pageId: string): string {
  return `settings-nav-${pageId.replace(/[^a-zA-Z0-9_-]/g, "-")}`;
}

export function buildSettingsPages(registry: readonly SettingDefinition[] = SETTINGS_REGISTRY): SettingsPageDefinition[] {
  const pages = new Map<string, SettingsPageDefinition>();
  for (const setting of registry) {
    const id = settingsPageId(setting.category, setting.subcategory);
    const page = pages.get(id);
    if (page) {
      page.settings.push(setting);
    } else {
      pages.set(id, {
        id,
        category: setting.category,
        subcategory: setting.subcategory,
        title: setting.subcategory ?? setting.category,
        settings: [setting],
      });
    }
  }
  return [...pages.values()];
}

interface SettingsSearchEntry {
  setting: SettingDefinition;
  searchableText: string;
}

/** A precomputed index derived entirely from the registry. */
export const SETTINGS_SEARCH_INDEX: readonly SettingsSearchEntry[] = SETTINGS_REGISTRY.map((setting) => ({
  setting,
  searchableText: [
    setting.label,
    setting.description ?? "",
    setting.category,
    setting.subcategory ?? "",
    ...(setting.keywords ?? []),
  ].join(" ").toLocaleLowerCase(),
}));

export function searchSettings(query: string): SettingDefinition[] {
  const terms = query.toLocaleLowerCase().trim().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [];
  return SETTINGS_SEARCH_INDEX
    .filter((entry) => terms.every((term) => entry.searchableText.includes(term)))
    .map((entry) => entry.setting);
}

export type SettingsSearchResult =
  | { kind: "setting"; setting: SettingDefinition }
  | { kind: "page"; page: SettingsPageDefinition };

export function searchSettingsAndPages(query: string): SettingsSearchResult[] {
  const terms = query.toLocaleLowerCase().trim().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [];
  const settingResults = searchSettings(query).map((setting) => ({ kind: "setting" as const, setting }));
  const pageResults = CUSTOM_SETTINGS_PAGES
    .filter((page) => {
      const searchableText = [page.title, page.category, page.subcategory ?? "", ...(page.keywords ?? [])]
        .join(" ")
        .toLocaleLowerCase();
      return terms.every((term) => searchableText.includes(term));
    })
    .map((page) => ({ kind: "page" as const, page }));
  return [...pageResults, ...settingResults];
}
