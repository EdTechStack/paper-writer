import { createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { MenuPopover, type MenuEntry } from "~/components/Menu";
import { bindPress } from "~/design/motion";
import { RowChevron } from "./icons";
import s from "./FieldRows.module.css";

/**
 * 04A value-column select: value left, 10 px chevron right (Degree, Body font,
 * Citations), opening the glass menu from the trigger.
 */
export function RowSelect(props: {
  label: string;
  value: JSX.Element;
  items: readonly MenuEntry[];
  onSelect: (id: string) => void;
  disabled?: boolean;
  valueClass?: string;
  valueStyle?: JSX.CSSProperties;
  ref?: (el: HTMLButtonElement) => void;
  onFocus?: () => void;
  onBlur?: () => void;
  menuWidth?: number;
}) {
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(trigger, () => !!props.disabled)));
  return (
    <>
      <button
        ref={(el) => {
          trigger = el;
          props.ref?.(el);
        }}
        type="button"
        class={s.selectTrigger}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={`${props.label}: ${props.value}`}
        disabled={props.disabled}
        onClick={() => setOpen((o) => !o)}
        onFocus={() => props.onFocus?.()}
        onBlur={() => props.onBlur?.()}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <span class={`${s.value} ${props.valueClass ?? ""}`} style={props.valueStyle}>
          {props.value}
        </span>
        <RowChevron class={s.chevron} />
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        width={props.menuWidth ?? 240}
        label={props.label}
        items={props.items}
        onSelect={(id) => props.onSelect(id)}
      />
    </>
  );
}
