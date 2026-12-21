import { Show, type JSX } from "solid-js";
import { Eyebrow } from "./Eyebrow";
import { createId, cx } from "./lib/overlay";
import s from "./SettingsRow.module.css";

export type SettingsRowProps = {
  /** Usually a string; settings search passes highlighted runs. */
  title: JSX.Element;
  subtitle?: JSX.Element;
  /** Trailing control (Toggle, Select, SegmentedControl, link button…). */
  control?: JSX.Element;
  /**
   * `settings` 13 / 12 px, 44–52 high (10A) · `form` 14/510 + 13 px subtitle,
   * padding 12 (11F settings list).
   */
  size?: "settings" | "form";
  /** Search highlight (Settings search filters rows across panes). */
  highlighted?: boolean;
  class?: string;
};

/** Title + subtitle + trailing control row with a hairline separator. */
export function SettingsRow(props: SettingsRowProps) {
  const id = createId("row");
  return (
    <div class={cx(s.row, props.size === "form" && s.form, !!props.subtitle && s.twoLine, props.highlighted && s.hl, props.class)}>
      <div class={s.text}>
        <div id={id} class={s.title}>
          {props.title}
        </div>
        <Show when={props.subtitle}>
          <div class={s.subtitle}>{props.subtitle}</div>
        </Show>
      </div>
      <div class={s.control} aria-labelledby={id}>
        {props.control}
      </div>
    </div>
  );
}

/** Section eyebrow + rows (10A "APPEARANCE"). */
export function SettingsSection(props: { title: string; children: JSX.Element; class?: string }) {
  const id = createId("set");
  return (
    <section class={cx(s.section, props.class)} aria-labelledby={id}>
      <Eyebrow variant="system" id={id} class={s.eyebrow}>
        {props.title}
      </Eyebrow>
      <div class={s.rows}>{props.children}</div>
    </section>
  );
}
