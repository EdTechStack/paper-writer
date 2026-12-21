/** Time wording for the crash banner ("Today at 09:12"). */
import { t } from "~/i18n";

const timeFormat = () => new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false });
const dateFormat = () => new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });

/** `Today at 09:12` when the crash is from today, else `5 Nov at 09:12`. */
export function crashWhen(iso: string, now: Date): string {
  const at = new Date(iso);
  const time = timeFormat().format(at);
  const sameDay =
    at.getFullYear() === now.getFullYear() && at.getMonth() === now.getMonth() && at.getDate() === now.getDate();
  if (sameDay) return t("recovery.crash.todayAt", { time });
  return t("recovery.crash.dateAt", { date: dateFormat().format(at), time });
}

/** File name of a project-relative path (`thesis.toml.corrupt`). */
export function fileName(path: string): string {
  return path.split("/").pop() ?? path;
}
