import { create } from "zustand";
import { toast } from "sonner";
import { MosaicBackendError } from "@/backend";
import type { MosaicErrorCode } from "./types";

/** Error codes rendered as an inline banner on top of the domain (Rule 5). */
const BANNER_CODES = new Set<MosaicErrorCode>(["IO", "INVALID_PATH", "INVALID_METADATA", "GIT", "EXPORT", "AUTH_REQUIRED", "NOT_A_PROJECT"]);

export interface Banner { code: MosaicErrorCode; message: string; context?: string }

type ConflictSink = (path: string) => void;
let conflictSink: ConflictSink | null = null;
export const registerConflictSink = (fn: ConflictSink) => { conflictSink = fn; };

interface NoticesState {
  banner: Banner | null;
  /** Central error funnel: banner for persistent errors, modal for conflicts, toast for the rest. */
  report: (error: unknown, context?: string) => void;
  dismiss: () => void;
}

export const useNoticesStore = create<NoticesState>((set) => ({
  banner: null,
  report: (error, context) => {
    if (error instanceof MosaicBackendError) {
      if (error.code === "CONFLICT") {
        const p = error.details?.path;
        if (typeof p === "string" && conflictSink) conflictSink(p);
        else toast.warning(error.message);
        return;
      }
      if (BANNER_CODES.has(error.code)) { set({ banner: { code: error.code, message: error.message, context } }); return; }
    }
    toast.error(error instanceof Error ? error.message : String(error));
  },
  dismiss: () => set({ banner: null }),
}));
