/** Pure formatting for the update row (Issue 7, 10A-update). `now` explicit so snapshots and tests are stable. */
import type { UpdateStatus } from "~/ipc/client";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "today at 09:12" · "yesterday at 18:40" · "3 Nov at 09:12". */
export function checkedAt(iso: string | null | undefined, at: Date): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const day = (x: Date) => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate());
  const days = Math.round((day(at) - day(d)) / 86_400_000);
  const time = `${hh}:${mm}`;
  if (days === 0) return `today at ${time}`;
  if (days === 1) return `yesterday at ${time}`;
  return `${d.getDate()} ${MONTHS[d.getMonth()]} at ${time}`;
}

/**
 * "Version 0.9.0 · Checked today at 09:12" under the up-to-date line; the
 * checking and error states say "Last checked" (board 10A-update).
 */
export function versionLine(s: UpdateStatus, at: Date, last = false): string {
  const checked = checkedAt(s.last_checked, at);
  if (!checked) return `Version ${s.current}`;
  return `Version ${s.current} · ${last ? "Last checked" : "Checked"} ${checked}`;
}
