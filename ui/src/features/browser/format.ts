/** Wording for the browser rows: "today", "yesterday", "Monday", "3 Nov". */
const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
const DAY = 24 * 60 * 60 * 1000;

/** The day part of the connected row: "today" / "yesterday" / "Monday" / "3 Nov". */
export function lastUsedWhen(iso: string | null, now: Date): string {
  if (!iso) return "today";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "today";
  const days = Math.round((startOfDay(now) - startOfDay(d)) / DAY);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 7) return WEEKDAYS[d.getDay()]!;
  return `${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

/** Weekday of the last sign of life ("Monday"), or null when there is none. */
export function silentSince(iso: string | null): string | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  return WEEKDAYS[d.getDay()]!;
}
