import { For, Match, Show, Switch } from "solid-js";
import { cx } from "./lib/overlay";
import s from "./Kbd.module.css";

export type KbdProps = {
  /** "⌘K" or ["⌘", "K"]. A string is split into keys for the `key` variant. */
  keys: string | string[];
  /**
   * `hint` plain UI text (sidebar "⌘K", menu shortcuts), `key` keycaps
   * (11G), `small` boxed mono label ("esc", 00F).
   */
  variant?: "hint" | "key" | "small";
  class?: string;
};

const SYMBOLS = new Set(["⌘", "⌥", "⇧", "⌃", "↩", "⎋", "⌫", "↑", "↓", "←", "→"]);

/** Keyboard shortcut hint (overview §7.2). */
export function Kbd(props: KbdProps) {
  const list = () => (Array.isArray(props.keys) ? props.keys : splitKeys(props.keys));
  const text = () => (Array.isArray(props.keys) ? props.keys.join("") : props.keys);
  return (
    <Switch>
      <Match when={(props.variant ?? "hint") === "hint"}>
        <kbd class={cx(s.hint, props.class)}>{text()}</kbd>
      </Match>
      <Match when={props.variant === "small"}>
        <kbd class={cx(s.small, props.class)}>{text()}</kbd>
      </Match>
      <Match when={props.variant === "key"}>
        <kbd class={cx(s.keys, props.class)}>
          <For each={list()}>{(k) => (
              <kbd class={cx(s.key, SYMBOLS.has(k) && s.symbol)}>
                <KeyText label={k} />
              </kbd>
            )}</For>
        </kbd>
      </Match>
    </Switch>
  );
}

/** The text of one key cap: the pluses of `Ctrl+Shift+K` step back (16D). */
export function KeyText(props: { label: string }) {
  return (
    <For each={props.label.split(/\+(?=.)/)}>
      {(part, i) => (
        <>
          <Show when={i() > 0}>
            <span class={s.plus}>+</span>
          </Show>
          {part}
        </>
      )}
    </For>
  );
}

/** "⌘⇧N" → ["⌘", "⇧", "N"]; words ("esc", "tab", `Ctrl+Alt+←`) stay whole: one cap per shortcut. */
export function splitKeys(keys: string): string[] {
  if (/\+./.test(keys)) return [keys];
  const out: string[] = [];
  let word = "";
  for (const ch of keys) {
    if (SYMBOLS.has(ch)) {
      if (word) out.push(word);
      word = "";
      out.push(ch);
    } else word += ch;
  }
  if (word) out.push(word);
  return out;
}
