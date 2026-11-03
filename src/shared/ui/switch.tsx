import * as S from "@radix-ui/react-switch";
import { cn } from "@/lib/utils";

export function Switch({ checked, onCheckedChange, label, className }: { checked: boolean; onCheckedChange: (v: boolean) => void; label?: string; className?: string }) {
  return (
    <label className={cn("inline-flex cursor-pointer items-center gap-2 text-xs text-muted", className)}>
      <S.Root checked={checked} onCheckedChange={onCheckedChange} className="relative h-4 w-7 rounded-full border border-border bg-field transition-colors data-[state=checked]:bg-accent">
        <S.Thumb className="block h-3 w-3 translate-x-0.5 rounded-full bg-card shadow transition-transform data-[state=checked]:translate-x-3.5" />
      </S.Root>
      {label}
    </label>
  );
}
