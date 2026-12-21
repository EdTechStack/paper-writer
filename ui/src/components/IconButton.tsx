import { onCleanup, onMount, splitProps, type JSX } from "solid-js";
import { bindPress } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./IconButton.module.css";

export type IconButtonProps = Omit<JSX.ButtonHTMLAttributes<HTMLButtonElement>, "aria-label"> & {
  /** Accessible name (required: icon-only). */
  label: string;
  icon: JSX.Element;
  /**
   * `control` 30×30 white circle (filter, Select) · `small` 28×28 white circle
   * (pane headers) · `tool` 32×26
   * inside a ToolbarGroup · `nav` 26×26 (Back/Forward pill) · `plain` 28×28 radius 8 (sidebar
   * gear/toggle) · `circle` 28×28 filled.
   */
  variant?: "control" | "small" | "tool" | "nav" | "plain" | "circle";
  /** Toggle state: dark fill with a white glyph + `aria-pressed` (05a rule 6). */
  on?: boolean;
  /** @deprecated use `on`. */
  active?: boolean;
};

/** Icon-only button (overview §7.5). Press feedback on pointer-down. */
export function IconButton(props: IconButtonProps) {
  const [local, rest] = splitProps(props, ["label", "icon", "variant", "on", "active", "class", "type", "ref"]);
  const pressed = () => local.on ?? local.active;
  let ref!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(ref, () => !!props.disabled)));
  return (
    <button
      ref={(el) => {
        ref = el;
        (local.ref as ((el: HTMLButtonElement) => void) | undefined)?.(el);
      }}
      type={local.type ?? "button"}
      class={cx(s.button, s[local.variant ?? "plain"], pressed() && s.on, local.class)}
      aria-label={local.label}
      title={local.label}
      aria-pressed={pressed() === undefined ? undefined : pressed()}
      {...rest}
    >
      {local.icon}
    </button>
  );
}
