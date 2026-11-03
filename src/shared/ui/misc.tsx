import type { HTMLAttributes, InputHTMLAttributes, ReactNode } from "react";
import { forwardRef } from "react";
import { cn, initials } from "@/lib/utils";

/** 6px status dots. No animation (design rule). */
export function StatusDot({ tone, className, title }: { tone: "amber" | "blue" | "green" | "red" | "accent"; className?: string; title?: string }) {
  const bg = { amber: "bg-amber", blue: "bg-blue", green: "bg-accent", red: "bg-danger", accent: "bg-accent" }[tone];
  return <span title={title} className={cn("inline-block h-1.5 w-1.5 shrink-0 rounded-full", bg, className)} />;
}

export function Avatar({ name, size = 24, className }: { name?: string | null; size?: number; className?: string }) {
  return (
    <span
      style={{ width: size, height: size, fontSize: Math.round(size * 0.4) }}
      className={cn("inline-flex shrink-0 items-center justify-center rounded-full bg-soft font-medium text-accent", className)}
    >
      {initials(name)}
    </span>
  );
}

export const Kbd = ({ children }: { children: ReactNode }) => (
  <kbd className="rounded border border-border bg-card px-1 font-sans text-[10px] text-muted">{children}</kbd>
);

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(function Input({ className, ...p }, ref) {
  return (
    <input
      ref={ref}
      className={cn("h-8 w-full rounded-input border border-transparent bg-field px-2.5 text-[13px] text-fg outline-none placeholder:text-faint focus:border-accent", className)}
      {...p}
    />
  );
});

export function Eyebrow({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={cn("text-[10.5px] uppercase tracking-[0.12em] text-faint", className)}>{children}</span>;
}

export function Spinner({ className }: { className?: string }) {
  return <span className={cn("inline-block h-3 w-3 animate-spin rounded-full border-2 border-border border-t-accent", className)} role="status" aria-label="Loading" />;
}

export function EmptyState({ title, action, className, ...p }: { title: string; action?: ReactNode } & HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={cn("flex h-full flex-col items-center justify-center gap-3 text-center text-muted", className)} {...p}>
      <p>{title}</p>
      {action}
    </div>
  );
}

/** Four-square mosaic mark (see reference top-left). */
export function MosaicLogo({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 28 28" aria-label="MosaicPlus">
      <rect x="1" y="1" width="12" height="12" rx="2" fill="var(--accent)" />
      <rect x="15" y="1" width="12" height="12" rx="2" fill="var(--accent)" opacity=".55" />
      <rect x="1" y="15" width="12" height="12" rx="2" fill="var(--accent)" opacity=".55" />
      <rect x="15" y="15" width="12" height="12" rx="2" fill="var(--accent)" />
    </svg>
  );
}
