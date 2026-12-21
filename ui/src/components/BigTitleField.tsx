import { splitProps, type JSX } from "solid-js";
import { cx } from "./lib/overlay";
import s from "./BigTitleField.module.css";

export type BigTitleFieldProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "onInput" | "value"> & {
  value: string;
  onInput: (value: string) => void;
  /** Accessible name; the sheet's visible prompt ("What's the working title?") is usually the label. */
  ariaLabel?: string;
  inputRef?: (el: HTMLInputElement) => void;
  class?: string;
};

/**
 * Sheet hero input (00C working title, 01C DOI): 32/38 bold −0.022em, accent
 * caret, 1.5 px accent underline.
 */
export function BigTitleField(props: BigTitleFieldProps) {
  const [local, rest] = splitProps(props, ["value", "onInput", "ariaLabel", "inputRef", "class"]);
  return (
    <div class={cx(s.field, local.class)}>
      <input
        ref={local.inputRef}
        class={s.input}
        value={local.value}
        aria-label={local.ariaLabel}
        onInput={(e) => local.onInput(e.currentTarget.value)}
        spellcheck={false}
        autocomplete="off"
        {...rest}
      />
    </div>
  );
}
