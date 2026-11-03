import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";
import boundaries from "eslint-plugin-boundaries";

/**
 * Layer rules (L0..L4). See README.md.
 *  L0 backend  <- L1 state/platform  <- L2 hooks  <- L3 domains/shared  <- app
 * Components in domains/* and shared/* must never import the backend bridge.
 */

export default defineConfig( // <- troque aqui
  { ignores: ["dist", "node_modules"] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: { "react-hooks": reactHooks, boundaries },
    settings: {
      "import/resolver": { typescript: { project: "./tsconfig.json" } },
      "boundaries/include": ["src/**/*"],
      "boundaries/elements": [
        { type: "backend", pattern: "src/backend/**" },
        { type: "platform", pattern: "src/platform/**" },
        { type: "lib", pattern: "src/lib/**" },
        { type: "state", pattern: "src/state/**" },
        { type: "hooks", pattern: "src/hooks/**" },
        { type: "ui", pattern: "src/shared/ui/**" },
        { type: "shared", pattern: "src/shared/**" },
        { type: "domains", pattern: "src/domains/**" },
        { type: "app", pattern: "src/app/**" },
        { type: "entry", pattern: "src/main.tsx" },
      ],
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "@typescript-eslint/no-unused-vars": ["warn", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }],
      "@typescript-eslint/no-explicit-any": "warn",
      "boundaries/element-types": [
        2,
        {
          default: "disallow",
          rules: [
            { from: "backend", allow: ["backend"] },
            { from: "platform", allow: ["platform", "lib"] },
            { from: "lib", allow: ["lib"] },
            { from: "state", allow: ["state", "backend", "platform", "lib"] },
            { from: "hooks", allow: ["hooks", "state", "backend", "platform", "lib"] },
            { from: "ui", allow: ["ui", "lib"] },
            { from: "shared", allow: ["shared", "ui", "state", "hooks", "platform", "lib"] },
            { from: "domains", allow: ["domains", "shared", "ui", "state", "hooks", "lib", "platform"] },
            { from: "app", allow: ["app", "domains", "shared", "ui", "state", "hooks", "backend", "platform", "lib"] },
            { from: "entry", allow: ["app", "state", "lib"] },
          ],
        },
      ],
    },
  },
  {
    // Belt and braces: works even when the import resolver cannot resolve aliases.
    files: ["src/domains/**/*.{ts,tsx}", "src/shared/**/*.{ts,tsx}"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            { group: ["@/backend", "@/backend/*", "**/backend", "**/backend/*", "@tauri-apps/*"], message: "L3 components must go through hooks (L2) or stores (L1), never the backend bridge." },
          ],
        },
      ],
    },
  },
);
