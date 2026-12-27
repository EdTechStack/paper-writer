/** Document Settings / Settings row that opens the citation style sheet. */
import { Show } from "solid-js";
import { t } from "~/i18n";
import { cx } from "~/components/lib/overlay";
import s from "./CitationStyleRow.module.css";

export function CitationStyleRowButton(props: {
  label: string;
  name: string;
  example?: string;
  /** Template sets the style: shown as "ACL · Set by the template", no fill. */
  locked?: boolean;
  variant?: "document" | "settings";
  disabled?: boolean;
  onClick: () => void;
}) {
  const variant = () => props.variant ?? "document";
  const shown = () => (props.locked ? `${props.name} · ${t("citations.picker.templateBadge")}` : props.name);
  const aria = () =>
    props.locked
      ? `${props.label}: ${shown()}`
      : `${props.label}: ${shown()}${props.example ? ` ${props.example}` : ""}`;
  return (
    <button
      type="button"
      class={cx(
        s.trigger,
        variant() === "settings" ? s.settings : s.document,
        props.locked && s.locked,
      )}
      aria-label={aria()}
      aria-haspopup="dialog"
      disabled={props.disabled}
      onClick={() => props.onClick()}
    >
      <span class={s.name}>{shown()}</span>
      <Show when={!props.locked && props.example}>
        <span class={s.example}>{props.example}</span>
      </Show>
      <span class={s.spacer} />
      <svg class={s.chevron} width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <path d="M4 2.5L6.5 5 4 7.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>
  );
}
