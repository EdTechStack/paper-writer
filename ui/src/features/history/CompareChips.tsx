/**
 * Compare header shared by Writing, Notes and Papers (05A/05F/05G/05H):
 * base chip → target chip, the location label, the area's own controls on the
 * right, and the 05K base picker (previous point, last milestone, older
 * milestones, the working tree).
 */
import { createMemo, createSignal, Show, type JSX } from "solid-js";
import { MenuPopover, type MenuEntry } from "~/components";
import { CompareArrow, ChevronDown } from "~/design/icons";
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { HistoryEntry } from "~/ipc/client";
import { baseOptions, sideLabel } from "./model";
import s from "./CompareChips.module.css";

export type CompareChipsProps = {
  entries: readonly HistoryEntry[];
  target: HistoryEntry;
  base: HistoryEntry | null;
  now: Date;
  location: string;
  onPickBase: (entry: HistoryEntry) => void;
  /** Extra class on the header (05F puts it inside the notes column, 48 px). */
  class?: string;
  /** Shown before the chips (Papers' changed-paper switcher). */
  leading?: JSX.Element;
  right?: JSX.Element;
};

export function CompareChips(props: CompareChipsProps) {
  const [open, setOpen] = createSignal(false);
  let chip: HTMLButtonElement | undefined;
  const options = createMemo(() => baseOptions(props.entries, props.target, props.base, props.now));

  const items = (): MenuEntry[] => {
    const out: MenuEntry[] = [{ kind: "header", label: t("history.compare.with", { label: sideLabel(props.target) }) }];
    for (const o of options()) {
      if (o.separator && out.length > 1) out.push({ kind: "separator" });
      out.push({
        kind: "item",
        id: o.key,
        label: o.label,
        trailing: <span class={s.meta}>{o.meta}</span>,
        checked: o.checked,
      });
    }
    out.push({ kind: "separator" });
    out.push({ kind: "item", id: "hint", label: t("history.compare.hint", { mod: KEY_LABELS.mod }), disabled: true });
    return out;
  };

  const pick = (key: string) => {
    const o = options().find((x) => x.key === key);
    setOpen(false);
    if (o) props.onPickBase(o.entry);
  };

  return (
    <header class={`${s.header}${props.class ? ` ${props.class}` : ""}`}>
      <div class={s.sides}>
        <Show when={props.leading}>{props.leading}</Show>
        <Show when={props.base}>
          {(b) => (
            <button
              ref={chip}
              type="button"
              class={s.baseChip}
              aria-haspopup="menu"
              aria-expanded={open()}
              title={t("history.compare.anotherPoint")}
              onClick={() => setOpen((o) => !o)}
            >
              <span class={s.oldChip}>{sideLabel(b())}</span>
              <CompareArrow class={s.arrow} />
              <span class={s.newChip}>{sideLabel(props.target)}</span>
              <ChevronDown size={8} class={s.chevron} />
            </button>
          )}
        </Show>
        <Show when={!props.base}>
          <span class={s.targetChip}>{sideLabel(props.target)}</span>
        </Show>
        <span class={s.location}>{props.location}</span>
      </div>
      <div class={s.actions}>{props.right}</div>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={() => chip ?? null}
        placement="bottom-start"
        width={300}
        label={t("history.compare.pickerTitle", { label: sideLabel(props.target) })}
        items={items()}
        onSelect={pick}
      />
    </header>
  );
}
