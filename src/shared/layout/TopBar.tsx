import { useState, type MouseEvent } from "react";
import { Minus, Square, X, ChevronDown } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useProjectStore } from "@/state";
import { useFileOps, useProjectPicker } from "@/hooks";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { MosaicLogo } from "@/shared/ui/misc";
import { SearchPalette } from "@/shared/search/SearchPalette";
import { CloneDialog } from "./CloneDialog";

const WINDOW_BUTTON = "inline-flex h-full w-12 shrink-0 items-center justify-center text-muted transition-colors hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent";

function isTitlebarInteractiveTarget(target: EventTarget | null): boolean {
  return target instanceof Element && Boolean(
    target.closest("[data-no-drag], button, input, textarea, a, [role='button']"),
  );
}

/** Full-width custom titlebar (compact, VS Code-like): project navigation, global search and native window actions. */
export function TopBar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const info = useProjectStore((s) => s.info);
  const { openExisting, createNew, closeProject } = useProjectPicker();
  const ops = useFileOps();
  const [clone, setClone] = useState(false);

  const reportWindowError = (action: string, error: unknown) => {
    console.error(`Could not ${action} the window`, error);
    toast.error(`Could not ${action} window`, {
      description: error instanceof Error ? error.message : String(error),
    });
  };

  const minimizeWindow = () => {
    if (!isTauri()) return;
    void getCurrentWindow().minimize().catch((error: unknown) => reportWindowError("minimize", error));
  };

  const toggleMaximize = async () => {
    if (!isTauri()) return;
    try {
      const currentWindow = getCurrentWindow();
      await currentWindow.toggleMaximize();
    } catch (error) {
      reportWindowError("maximize or restore", error);
    }
  };

  const closeWindow = () => {
    if (!isTauri()) return;
    // Tauri's ExitRequested handler performs the application's normal shutdown cleanup.
    void getCurrentWindow().close().catch((error: unknown) => reportWindowError("close", error));
  };

  const handleTitlebarMouseDown = (event: MouseEvent<HTMLElement>) => {
    if (event.button !== 0 || isTitlebarInteractiveTarget(event.target) || !isTauri()) return;

    // Tauri reports the click count on mousedown; handle double-click before starting a drag.
    if (event.detail === 2) {
      event.preventDefault();
      void toggleMaximize();
      return;
    }
    if (event.detail !== 1) return;

    void getCurrentWindow().startDragging().catch((error: unknown) => {
      console.error("Could not start dragging the application window", error);
    });
  };

  return (
    <header
      className="flex h-9 min-h-9 shrink-0 items-center gap-2 border-b border-border bg-bg pr-0"
      onMouseDown={handleTitlebarMouseDown}
    >
      {/* Same width as the activity bar (w-12) so the logo lines up with the icons below. */}
      <div className="flex h-full w-12 shrink-0 items-center justify-center">
        <MosaicLogo size={22} />
      </div>

      <Menu>
        <MenuTrigger className="flex min-w-0 max-w-[220px] shrink items-center gap-1 rounded-card px-2 py-1 text-sm font-semibold hover:bg-hover data-[state=open]:bg-hover" data-no-drag>
          <span className="truncate">{info?.name ?? "No project"}</span>
          <ChevronDown size={14} className="shrink-0 text-muted" />
        </MenuTrigger>
        <MenuContent>
          <MenuItem onSelect={() => void openExisting()}>Open project…</MenuItem>
          <MenuItem onSelect={() => void createNew()}>Create project…</MenuItem>
          <MenuItem onSelect={() => setClone(true)}>Clone project…</MenuItem>
          <MenuSeparator />
          <MenuItem onSelect={() => void ops.revealOnDisk()}>Reveal in file manager</MenuItem>
          <MenuItem onSelect={() => void closeProject()}>Close project</MenuItem>
        </MenuContent>
      </Menu>

      {/* Search: centered with a max width and side padding so it never touches the window controls. */}
      <div className="min-w-0 flex-1 px-2" data-no-drag>
        <div className="mx-auto w-full max-w-[480px]">
          <SearchPalette onOpenSettings={onOpenSettings} />
        </div>
      </div>

      <div className="flex h-full shrink-0 items-center" data-no-drag role="group" aria-label="Window controls">
        <button type="button" onClick={minimizeWindow} className={WINDOW_BUTTON} aria-label="Minimize window" title="Minimize">
          <Minus size={15} strokeWidth={1.7} />
        </button>
        <button
          type="button"
          onClick={() => void toggleMaximize()}
          className={WINDOW_BUTTON}
          aria-label="Toggle maximize window"
          title="Maximize / Restore"
        >
          <Square size={12} strokeWidth={1.7} />
        </button>
        <button
          type="button"
          onClick={closeWindow}
          className={`${WINDOW_BUTTON} hover:bg-danger hover:text-white focus-visible:outline-danger`}
          aria-label="Close window"
          title="Close"
        >
          <X size={16} strokeWidth={1.7} />
        </button>
      </div>

      <CloneDialog open={clone} onOpenChange={setClone} />
    </header>
  );
}