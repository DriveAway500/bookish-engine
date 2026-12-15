import { useState } from "react";
import { ProjectImage } from "@/lib/markdown/assets";
import { cn } from "@/lib/utils";

/** Read-only view of a project image. A click switches between fitting the panel and actual size. */
export function ImageView({ path, label }: { path: string; label: string }) {
  const [actual, setActual] = useState(false);
  return (
    <div className="relative min-h-0 min-w-0 flex-1">
      <div className="absolute inset-0 flex overflow-auto p-6">
        <button
          type="button"
          onClick={() => setActual(!actual)}
          title={actual ? "Fit to panel" : "Show actual size"}
          aria-pressed={actual}
          className={cn("m-auto flex items-center justify-center", actual ? "shrink-0 cursor-zoom-out" : "h-full w-full min-h-0 cursor-zoom-in")}
        >
          <span className={cn("flex items-center justify-center", actual ? "" : "h-full w-full")} style={{ containerType: actual ? undefined : "size" }}>
            <span className="flex">
              <ProjectImage path={path} alt={label} className={actual ? "max-w-none" : "max-h-[100cqh] max-w-[100cqw]"} />
            </span>
          </span>
        </button>
      </div>
    </div>
  );
}