import { said, type Said } from "./lang/words";

/** Extract a human-readable message from a Tauri AppError or any thrown value. */
export function fmtErr(err: unknown): string {
  if (err && typeof err === "object" && "message" in err) {
    const { message, said: parts } = err as { message: string; said?: Said };
    return said(parts ?? message);
  }
  return String(err);
}
