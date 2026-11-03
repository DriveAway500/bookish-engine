import * as R from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export const Dialog = R.Root;
export const DialogTrigger = R.Trigger;
export const DialogClose = R.Close;

export function DialogContent({ title, description, children, className, hideClose }: {
  title: string; description?: string; children: ReactNode; className?: string; hideClose?: boolean;
}) {
  return (
    <R.Portal>
      <R.Overlay className="fixed inset-0 z-40 animate-fade bg-black/30" />
      <R.Content
        className={cn(
          "fixed left-1/2 top-[14vh] z-50 w-[min(560px,92vw)] -translate-x-1/2 animate-fade rounded-card border border-border bg-bg shadow-[0_16px_48px_rgba(20,30,20,.22)] outline-none",
          className,
        )}
      >
        <div className="flex items-start justify-between px-5 pt-4">
          <div>
            <R.Title className="font-serif text-lg font-medium">{title}</R.Title>
            {description ? <R.Description className="mt-0.5 text-xs text-muted">{description}</R.Description> : <R.Description className="sr-only">{title}</R.Description>}
          </div>
          {!hideClose && (
            <R.Close className="rounded-input p-1 text-muted hover:bg-hover hover:text-fg" aria-label="Close"><X size={16} /></R.Close>
          )}
        </div>
        {children}
      </R.Content>
    </R.Portal>
  );
}
