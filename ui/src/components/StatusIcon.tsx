import { Match, Switch } from "solid-js";
import { CheckBadge } from "~/design/icons";
import { t } from "~/i18n";
import { Spinner } from "./Spinner";
import { cx } from "./lib/overlay";
import s from "./StatusIcon.module.css";

export type StatusState = "waiting" | "active" | "done" | "failed";

/**
 * 22 px status slot for checklist rows (11D install rows, 11G summary, Settings
 * › Components): grey ring, accent spinner arc, green check badge, red alert.
 */
export function StatusIcon(props: { state: StatusState; class?: string }) {
  const label = () =>
    ({ waiting: t("common.waiting"), active: t("common.inProgress"), done: t("common.done"), failed: t("common.failed") })[
      props.state
    ];
  return (
    <span class={cx(s.slot, props.class)} role="img" aria-label={label()}>
      <Switch>
        <Match when={props.state === "waiting"}>
          <span class={s.ring} />
        </Match>
        <Match when={props.state === "active"}>
          <Spinner size={20} label={t("common.inProgress")} />
        </Match>
        <Match when={props.state === "done"}>
          <span class={s.done}>
            <CheckBadge color="var(--c-bg)" />
          </span>
        </Match>
        <Match when={props.state === "failed"}>
          <span class={s.failed}>
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" aria-hidden="true">
              <path d="M6 3v3.6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />
              <circle cx="6" cy="9" r="1" fill="currentColor" />
            </svg>
          </span>
        </Match>
      </Switch>
    </span>
  );
}
