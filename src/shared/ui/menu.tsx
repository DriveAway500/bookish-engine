import * as D from "@radix-ui/react-dropdown-menu";
import * as C from "@radix-ui/react-context-menu";
import { Check } from "lucide-react";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "@/lib/utils";

const panel = "z-50 min-w-[180px] animate-pop rounded-card border border-border bg-card p-1 text-[13px] text-fg shadow-[0_8px_24px_rgba(30,40,30,.14)]";
const item = "flex cursor-default select-none items-center gap-2 rounded-input px-2 py-1.5 outline-none data-[disabled]:opacity-45 data-[highlighted]:bg-hover";

/* ---------- Dropdown ---------- */
export const Menu = D.Root;
export const MenuTrigger = D.Trigger;
export function MenuContent({ className, align = "start", sideOffset = 6, ...p }: ComponentPropsWithoutRef<typeof D.Content>) {
  return <D.Portal><D.Content align={align} sideOffset={sideOffset} className={cn(panel, className)} {...p} /></D.Portal>;
}
export function MenuItem({ className, danger, ...p }: ComponentPropsWithoutRef<typeof D.Item> & { danger?: boolean }) {
  return <D.Item className={cn(item, danger && "text-danger", className)} {...p} />;
}
export function MenuCheckItem({ className, children, ...p }: ComponentPropsWithoutRef<typeof D.CheckboxItem>) {
  return (
    <D.CheckboxItem className={cn(item, "pl-7 relative", className)} {...p}>
      <D.ItemIndicator className="absolute left-2"><Check size={13} /></D.ItemIndicator>
      {children}
    </D.CheckboxItem>
  );
}
export const MenuSeparator = ({ className }: { className?: string }) => <D.Separator className={cn("my-1 h-px bg-border", className)} />;
export const MenuLabel = ({ children }: { children: React.ReactNode }) => <D.Label className="px-2 py-1 text-[11px] uppercase tracking-wide text-faint">{children}</D.Label>;

/* ---------- Context menu ---------- */
export const ContextMenu = C.Root;
export const ContextTrigger = C.Trigger;
export function ContextContent({ className, ...p }: ComponentPropsWithoutRef<typeof C.Content>) {
  return <C.Portal><C.Content className={cn(panel, className)} {...p} /></C.Portal>;
}
export function ContextItem({ className, danger, ...p }: ComponentPropsWithoutRef<typeof C.Item> & { danger?: boolean }) {
  return <C.Item className={cn(item, danger && "text-danger", className)} {...p} />;
}
export const ContextSeparator = () => <C.Separator className="my-1 h-px bg-border" />;
