/**
 * Debug builds only: mirror `console.warn/error`, uncaught errors and unhandled
 * rejections into the Rust log (`dev_log`), where agents can read them.
 */
import { commands, inTauri } from "~/ipc/client";

function text(args: unknown[]): string {
  return args
    .map((a) => (a instanceof Error ? `${a.message}\n${a.stack ?? ""}` : typeof a === "string" ? a : safeJson(a)))
    .join(" ");
}

function safeJson(v: unknown): string {
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

export function installDevConsole() {
  if (!import.meta.env.DEV || !inTauri) return;
  const send = (level: "warn" | "error", args: unknown[]) => void commands.devLog(level, text(args)).catch(() => {});
  for (const level of ["warn", "error"] as const) {
    const original = console[level].bind(console);
    console[level] = (...args: unknown[]) => {
      original(...args);
      send(level, args);
    };
  }
  window.addEventListener("error", (e) => send("error", [e.error ?? e.message]));
  window.addEventListener("unhandledrejection", (e) => send("error", ["Unhandled rejection:", e.reason]));
}
