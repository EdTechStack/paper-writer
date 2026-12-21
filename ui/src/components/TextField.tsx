import { Show, splitProps, untrack, type JSX } from "solid-js";
import { createId, cx } from "./lib/overlay";
import s from "./TextField.module.css";

export type TextFieldProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "prefix" | "onInput" | "value"> & {
  value: string;
  onInput: (value: string) => void;
  /** Field label above the input (11B: 13/590 `--c-text-2`). */
  label?: string;
  /** Fixed muted prefix inside the field, e.g. `github.com/<login>/` (11F). */
  prefix?: string;
  /** Trailing slot inside the field (11B university match chip, a spinner, …). */
  suffix?: JSX.Element;
  /** JetBrains Mono for value + prefix (11F repository name). */
  mono?: boolean;
  /** Inline error under the field (red, replaces `hint`). */
  error?: string | null;
  hint?: JSX.Element;
  /** Force the focused look (for the gallery / deep-link screenshots). */
  focused?: boolean;
  inputRef?: (el: HTMLInputElement) => void;
  class?: string;
};

/**
 * Text field (overview §7.5): filled `--c-field`, radius 10, 40 high; focused =
 * white with the accent ring `--sh-field-focus` (11B / 11F).
 */
export function TextField(props: TextFieldProps) {
  const [local, rest] = splitProps(props, [
    "value",
    "onInput",
    "label",
    "prefix",
    "suffix",
    "mono",
    "error",
    "hint",
    "focused",
    "inputRef",
    "class",
    "id",
  ]);
  const id = untrack(() => local.id) ?? createId("field");
  const msgId = `${id}-msg`;
  return (
    <div class={cx(s.wrap, local.class)}>
      <Show when={local.label}>
        <label class={s.label} for={id}>
          {local.label}
        </label>
      </Show>
      <div
        class={cx(s.field, local.mono && s.mono, local.focused && s.focused, !!local.error && s.invalid, !!local.suffix && s.withSuffix)}
      >
        <Show when={local.prefix}>
          <span class={s.prefix} aria-hidden="true">
            {local.prefix}
          </span>
        </Show>
        <input
          ref={local.inputRef}
          id={id}
          class={s.input}
          value={local.value}
          onInput={(e) => local.onInput(e.currentTarget.value)}
          aria-invalid={!!local.error || undefined}
          aria-describedby={local.error || local.hint ? msgId : undefined}
          spellcheck={false}
          autocomplete="off"
          {...rest}
        />
        {local.suffix}
      </div>
      <Show when={local.error || local.hint}>
        <div id={msgId} class={cx(s.message, !!local.error && s.error)} role={local.error ? "alert" : undefined}>
          {local.error ?? local.hint}
        </div>
      </Show>
    </div>
  );
}
