/**
 * Glass batch bar of Select mode (01I Library, 00G All Papers, 08C Citations;
 * 05a rule 7 bottom line): "2 selected | actions… | ×". Shown while Select
 * mode is on and at least one row is checked; enters from below with
 * `spring.snappy`, exits the same way.
 */
import { For, Show, type JSX } from "solid-js";
import { createPresence, cx } from "~/components";
import { move, setInstant } from "~/design/motion";
import { t } from "~/i18n";
import bottom from "~/components/BottomBar.module.css";
import s from "./SelectBar.module.css";

export type SelectAction = {
  id: string;
  label: string;
  icon: JSX.Element;
  /** Accent-filled pill (08C "Copy BibTeX"); default = accent text action. */
  primary?: boolean;
  run: (anchor: HTMLElement) => void;
};

export function SelectBar(props: { count: number; actions: SelectAction[]; onClose: () => void; label: string; closeLabel?: string }) {
  // Keep the last count while the bar exits.
  let last = 1;
  const shown = () => (props.count >= 1 ? (last = props.count) : last);
  const presence = createPresence(() => props.count >= 1, {
    enter: (el) => {
      setInstant(el, { y: 12, opacity: 0 });
      return move(el, { y: 0, opacity: 1 }, "snappy");
    },
    exit: (el) => move(el, { y: 12, opacity: 0 }, "snappy"),
    reenter: (el) => move(el, { y: 0, opacity: 1 }, "snappy"),
  });
  return (
    <Show when={presence.mounted()}>
      <div class={cx(s.wrap, bottom.line)}>
        <div ref={presence.ref} class={cx(bottom.bar, s.bar)} role="toolbar" aria-label={props.label}>
          <span class={s.count}>{t("tables.selected", { count: shown() })}</span>
          <span class={s.sep} />
          <For each={props.actions}>
            {(a) => (
              <button type="button" class={cx(s.action, a.primary && s.primary)} onClick={(e) => a.run(e.currentTarget)}>
                {a.icon}
                {a.label}
              </button>
            )}
          </For>
          <span class={cx(s.sep, s.sepEnd)} />
          <button
            type="button"
            class={s.close}
            aria-label={props.closeLabel ?? t("tables.leaveSelect")}
            title={`${props.closeLabel ?? t("tables.leaveSelect")} (Esc)`}
            onClick={() => props.onClose()}
          >
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
              <path d="M3 3l6 6M9 3l-6 6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
            </svg>
          </button>
        </div>
      </div>
    </Show>
  );
}
