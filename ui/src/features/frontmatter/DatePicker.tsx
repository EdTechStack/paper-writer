import { createSignal, For, untrack } from "solid-js";
import { MonthNext, MonthPrev } from "./icons";
import { monthGrid, parseIsoDate, toIsoDate } from "./model";
import { t } from "~/i18n";
import s from "./DatePicker.module.css";

const MONTH = new Intl.DateTimeFormat("en-GB", { month: "long", year: "numeric", timeZone: "UTC" });
const WEEKDAYS = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/**
 * Month calendar for the Submission date popover. Weeks start on Monday;
 * arrow keys move the day, PageUp/PageDown the month, ↩ picks.
 */
export function DatePicker(props: { value: string; today: string; onPick: (iso: string) => void }) {
  // Initial month/cursor only; the picker is re-created each time the popover opens.
  const initial = untrack(() => ({ value: props.value, today: props.today }));
  const start = parseIsoDate(initial.value) ?? parseIsoDate(initial.today) ?? new Date();
  const [view, setView] = createSignal({ y: start.getUTCFullYear(), m: start.getUTCMonth() });
  const [cursor, setCursor] = createSignal(initial.value || initial.today);
  const days = () => monthGrid(view().y, view().m);
  const shiftMonth = (d: number) =>
    setView((v) => {
      const m = v.m + d;
      return { y: v.y + Math.floor(m / 12), m: ((m % 12) + 12) % 12 };
    });

  const moveCursor = (deltaDays: number) => {
    const c = parseIsoDate(cursor()) ?? start;
    const n = new Date(c.getTime() + deltaDays * 86_400_000);
    const iso = toIsoDate(n.getUTCFullYear(), n.getUTCMonth(), n.getUTCDate());
    setCursor(iso);
    setView({ y: n.getUTCFullYear(), m: n.getUTCMonth() });
    queueMicrotask(() => grid?.querySelector<HTMLButtonElement>(`[data-iso="${iso}"]`)?.focus());
  };
  let grid: HTMLDivElement | undefined;

  return (
    <div class={s.picker}>
      <div class={s.header}>
        <button type="button" class={s.nav} aria-label={t("frontmatter.previousMonth")} onClick={() => shiftMonth(-1)}>
          <MonthPrev />
        </button>
        <div class={s.month} aria-live="polite">
          {MONTH.format(new Date(Date.UTC(view().y, view().m, 1)))}
        </div>
        <button type="button" class={s.nav} aria-label={t("frontmatter.nextMonth")} onClick={() => shiftMonth(1)}>
          <MonthNext />
        </button>
      </div>
      <div class={s.weekdays} aria-hidden="true">
        <For each={WEEKDAYS}>{(d) => <span>{d}</span>}</For>
      </div>
      <div
        ref={grid}
        class={s.grid}
        role="grid"
        aria-label={t("frontmatter.chooseDate")}
        onKeyDown={(e) => {
          const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7, PageUp: -30, PageDown: 30 }[e.key];
          if (step !== undefined) {
            e.preventDefault();
            moveCursor(step);
          }
        }}
      >
        <For each={days()}>
          {(d) => (
            <button
              type="button"
              data-iso={d.iso}
              class={s.day}
              classList={{
                [s.out!]: !d.inMonth,
                [s.selected!]: d.iso === props.value,
                [s.today!]: d.iso === props.today,
              }}
              tabIndex={d.iso === cursor() ? 0 : -1}
              data-autofocus={d.iso === cursor() ? "" : undefined}
              aria-selected={d.iso === props.value}
              aria-label={d.iso}
              onClick={() => props.onPick(d.iso)}
            >
              {d.day}
            </button>
          )}
        </For>
      </div>
    </div>
  );
}
