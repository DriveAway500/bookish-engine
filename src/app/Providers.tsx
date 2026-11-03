import { useEffect, type ReactNode } from "react";
import { Toaster } from "sonner";
import { useUiConfigStore } from "@/state";

/** Theme (class on <html>, follows the OS when "system") + toaster. */
export function Providers({ children }: { children: ReactNode }) {
  const theme = useUiConfigStore((s) => s.theme);
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && mq.matches));
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [theme]);
  return (
    <>
      {children}
      <Toaster position="bottom-right" toastOptions={{ style: { background: "var(--card)", color: "var(--fg)", border: "1px solid var(--border)", fontSize: 13 } }} />
    </>
  );
}
