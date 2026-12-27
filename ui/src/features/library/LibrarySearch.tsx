import { t } from "~/i18n";
import { ARIA_MOD } from "~/shell/keyboardMap";
import { SHORTCUTS } from "~/shell/shortcuts";
/**
 * Toolbar "Search library ⌘F" (01A; Citations 08A "Search citations") with the focused state of 01E: accent ring
 * 1 px + 3.5 px soft, dark magnifier, clear ⓧ instead of the shortcut. Esc clears.
 */
import { Show } from "solid-js";
import { Search } from "~/design/icons";
import { ClearX } from "./icons";
import s from "./LibrarySearch.module.css";

export function LibrarySearch(props: {
  value: string;
  onInput: (v: string) => void;
  placeholder: string;
  inputRef?: (el: HTMLInputElement) => void;
  onKeyDown?: (e: KeyboardEvent) => void;
  /** Field width (Library 240, Citations 220). */
  width?: number;
  /** Painted focus state (deep link 01E, where the window may not hold focus). */
  forceFocus?: boolean;
}) {
  let input!: HTMLInputElement;
  return (
    <label
      class={s.field}
      classList={{ [s.filled!]: props.value.length > 0, [s.forceFocus!]: !!props.forceFocus }}
      style={props.width ? { width: `${props.width}px` } : undefined}
    >
      <Search class={s.icon} />
      <input
        ref={(el) => {
          input = el;
          props.inputRef?.(el);
        }}
        class={s.input}
        type="search"
        placeholder={props.placeholder}
        aria-label={props.placeholder}
        aria-keyshortcuts={`${ARIA_MOD}+F`}
        value={props.value}
        spellcheck={false}
        autocomplete="off"
        onInput={(e) => props.onInput(e.currentTarget.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && props.value) {
            e.preventDefault();
            e.stopPropagation();
            props.onInput("");
            return;
          }
          if (e.key === "Escape") input.blur();
          props.onKeyDown?.(e);
        }}
      />
      <Show when={props.value} fallback={<Show when={SHORTCUTS["search.contextual"]}>{(find) => <span class={s.kbd}>{t("research.f", { find: find() })}</span>}</Show>} >
        <button
          type="button"
          class={s.clear}
          aria-label={t("research.clearSearch")}
          onPointerDown={(e) => e.preventDefault()}
          onClick={() => {
            props.onInput("");
            input.focus();
          }}
        >
          <ClearX color="#FFFFFF" />
        </button>
      </Show>
    </label>
  );
}
