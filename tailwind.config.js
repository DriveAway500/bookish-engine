const v = (n) => `var(--${n})`;
/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: v("bg"), rail: v("rail"), field: v("field"), soft: v("soft"), hover: v("hover"),
        border: v("border"), fg: v("fg"), muted: v("muted"), faint: v("faint"),
        accent: v("accent"), "accent-fg": v("accent-fg"), amber: v("amber"), blue: v("blue"),
        card: v("card"), canvas: v("canvas"), danger: v("danger"),
        "del-bg": v("del-bg"), "del-fg": v("del-fg"), "add-bg": v("add-bg"), "add-fg": v("add-fg"),
      },
      fontFamily: {
        sans: ['"Inter Variable"', "Inter", "system-ui", "sans-serif"],
        serif: ['"Lora Variable"', "Lora", "Georgia", "serif"],
        mono: ['"JetBrains Mono Variable"', "JetBrains Mono", "ui-monospace", "monospace"],
      },
      borderRadius: { card: "6px", input: "4px" },
      keyframes: {
        fade: { from: { opacity: "0" }, to: { opacity: "1" } },
        pop: { from: { opacity: "0", transform: "translateY(-2px) scale(.98)" }, to: { opacity: "1", transform: "none" } },
      },
      animation: { fade: "fade 140ms ease-out", pop: "pop 120ms ease-out" },
    },
  },
  plugins: [],
};
