import { invoke } from "@tauri-apps/api/core";
import { normalizeBackendError } from "./errors";

/** Single typed boundary for all calls from the React application to Rust. */
export async function invokeBackend<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error: unknown) {
    throw normalizeBackendError(error);
  }
}
