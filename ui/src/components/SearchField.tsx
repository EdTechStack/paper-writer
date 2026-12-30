import { onCleanup, onMount, Show } from "solid-js";
import { Search } from "~/design/icons";
import { bindPress } from "~/design/motion";
import { Kbd } from "./Kbd";
import { cx } from "./lib/overlay";
import s from "./SearchField.module.css";

export type SearchFieldProps = {
  placeholder: string;
  /** Shortcut hint at the right ("⌘K", "⌘F"). */
  shortcut?: string;
  /**
   * `sidebar` 28 px filled `#0000000B` radius 8 (00B, 01A) · `toolbar` 30 px
   * white pill with `--sh-control`, 240 wide (01A "Search library") · `sheet`
   * 32 px filled field, full width (12A).
   */
  variant?: "sidebar" | "toolbar" | "sheet";
  /** Button mode: the field only opens something (e.g. the ⌘K palette). */
  onActivate?: () => void;
  /** Input mode. */
  value?: string;
  onInput?: (value: string) => void;
  inputRef?: (el: HTMLInputElement) => void;
  /** Shows a clear button while text is typed. */
  clearable?: boolean;
  class?: string;
};

/** Search field (sidebar / toolbar). Renders a button when `onActivate` is given. */
export function SearchField(props: SearchFieldProps) {
  let btn: HTMLButtonElement | undefined;
  onMount(() => btn && onCleanup(bindPress(btn)));
  const cls = () => cx(s.field, s[props.variant ?? "sidebar"], props.clearable && s.clearable, props.class);
  const hint = () => (
    <Show when={props.shortcut}>
      <Kbd keys={props.shortcut!} class={props.variant === "toolbar" ? s.kbdCode : undefined} />
    </Show>
  );
  return (
    <Show
      when={props.onActivate}
      fallback={
        <label class={cls()}>
          <Search class={s.icon} size={14} />
          <input
            ref={props.inputRef}
            class={s.input}
            type="search"
            placeholder={props.placeholder}
            value={props.value ?? ""}
            onInput={(e) => props.onInput?.(e.currentTarget.value)}
            spellcheck={false}
            autocomplete="off"
          />
          {hint()}
        </label>
      }
    >
      <button ref={btn} type="button" class={cls()} onClick={() => props.onActivate?.()} aria-keyshortcuts={props.shortcut}>
        <Search class={s.icon} size={14} />
        <span class={s.placeholder}>{props.placeholder}</span>
        {hint()}
      </button>
    </Show>
  );
}
