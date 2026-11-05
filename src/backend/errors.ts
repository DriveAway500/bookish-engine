import type { MosaicErrorCode, MosaicErrorPayload } from "./types";

const ERROR_CODES = new Set<MosaicErrorCode>([
  "IO",
  "INVALID_PATH",
  "INVALID_METADATA",
  "GIT",
  "CONFLICT",
  "NOT_A_PROJECT",
  "AUTH_REQUIRED",
  "EXPORT",
  "NOT_FOUND",
  "ALREADY_EXISTS",
  "UNSUPPORTED",
  "NO_PROJECT_OPEN",
  "INTERNAL",
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isMosaicErrorPayload(value: unknown): value is MosaicErrorPayload {
  if (!isRecord(value)) return false;

  return (
    typeof value.code === "string" &&
    ERROR_CODES.has(value.code as MosaicErrorCode) &&
    typeof value.message === "string" &&
    (value.details === null || isRecord(value.details))
  );
}

/** Error returned by one of the Rust commands, preserving its stable code. */
export class MosaicBackendError extends Error {
  readonly code: MosaicErrorCode;
  readonly details: Record<string, unknown> | null;

  constructor(payload: MosaicErrorPayload) {
    super(payload.message);
    this.name = "MosaicBackendError";
    this.code = payload.code;
    this.details = payload.details;
  }
}

/** Converts Tauri's rejected invoke value into a useful Error instance. */
export function normalizeBackendError(value: unknown): Error {
  if (value instanceof Error) return value;
  if (isMosaicErrorPayload(value)) return new MosaicBackendError(value);

  if (typeof value === "string") {
    return new Error(value);
  }

  if (isRecord(value) && typeof value.message === "string") {
    return new Error(value.message);
  }

  return new Error("Unknown error while communicating with the MosaicPlus backend.");
}
