import { create } from "zustand";
import { toast } from "sonner";
import { MosaicBackendError } from "@/backend";
import type { MosaicErrorCode } from "./types";

/** Error codes rendered as an inline banner on top of the domain. */
const BANNER_CODES = new Set<MosaicErrorCode>([
  "IO", "INVALID_PATH", "INVALID_METADATA", "GIT", "EXPORT",
  "AUTH_REQUIRED", "NOT_A_PROJECT", "NOT_FOUND",
]);

export interface Banner { code: MosaicErrorCode; message: string; context?: string }
type ConflictSink = (path: string) => void;
type NoProjectSink = () => void;
let conflictSink: ConflictSink | null = null;
let noProjectSink: NoProjectSink | null = null;

export const registerConflictSink = (fn: ConflictSink) => { conflictSink = fn; };
export const registerNoProjectSink = (fn: NoProjectSink) => { noProjectSink = fn; };

interface NoticesState {
  banner: Banner | null;
  /** Central error funnel: banner for persistent errors, modal for file conflicts, toast for transient errors. */
  report: (error: unknown, context?: string) => void;
  dismiss: () => void;
}

export const useNoticesStore = create<NoticesState>((set) => ({
  banner: null,
  report: (error, context) => {
    if (error instanceof MosaicBackendError) {
      if (error.code === "CONFLICT") {
        const path = error.details?.path;
        if (typeof path === "string" && conflictSink) conflictSink(path);
        else toast.warning(error.message);
        return;
      }

      // Missing book/canvas metadata is an expected first-run state, not an error.
      if (error.code === "NOT_FOUND" && (context === "book-load" || context === "canvas-load")) return;
      // Dialogs that create or move paths display this error inline next to the input.
      if (error.code === "NOT_FOUND" && ["new-file", "new-folder", "rename", "move"].includes(context ?? "")) return;

      if (error.code === "ALREADY_EXISTS") return; // handled inline by the dialog that initiated the operation

      if (error.code === "UNSUPPORTED") {
        toast.warning("This file cannot be edited", { description: error.message });
        return;
      }

      if (error.code === "NO_PROJECT_OPEN") {
        set({ banner: null });
        noProjectSink?.();
        toast.error("The project is no longer open. Return to the project picker.");
        return;
      }

      if (error.code === "AUTH_REQUIRED") {
        const remote = error.details?.remote;
        set({ banner: {
          code: error.code,
          message: typeof remote === "string" ? `Authentication is required for remote “${remote}”.` : error.message,
          context,
        } });
        return;
      }

      if (error.code === "GIT" && context === "pull") {
        toast.warning("Create a version first", { description: "Receive remote changes only after committing the current working folder." });
        return;
      }

      if (BANNER_CODES.has(error.code)) {
        set({ banner: { code: error.code, message: error.message, context } });
        return;
      }
    }
    toast.error(error instanceof Error ? error.message : String(error));
  },
  dismiss: () => set({ banner: null }),
}));
