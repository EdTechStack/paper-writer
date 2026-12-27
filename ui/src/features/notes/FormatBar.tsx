import { t } from "~/i18n";
/**
 * The Notes format bar: B · I · H · bullets · checklist | @ cite · [[ link
 * (+ "● Saved" in 07A). Acts on `view()`: the editor that has (or last had)
 * focus. `variant="note"` = 07A (Paper LJC-0), `"panel"` = the reader's paper
 * note (02A, Paper 12OX-0).
 */
import type { EditorView } from "@codemirror/view";
import { Show, type JSX } from "solid-js";
import { cx } from "~/components";
import { Checklist, ListBullets } from "~/design/icons";
import { withShortcut } from "~/shell/shortcuts";
import {
  insertTrigger,
  toggleBold,
  toggleBullet,
  toggleHeading,
  toggleItalic,
  toggleTask,
} from "./editor/commands";
import type { SaveState } from "./session";
import s from "./FormatBar.module.css";

export type FormatBarProps = {
  view: () => EditorView | undefined;
  variant?: "note" | "panel";
  /** 07A "● Saved" / "Editing" / "Not saved". */
  saveState?: SaveState;
  class?: string;
};

export function FormatBar(props: FormatBarProps) {
  const run = (f: (v: EditorView) => boolean) => (e: MouseEvent) => {
    e.preventDefault();
    const v = props.view();
    if (!v) return;
    f(v);
    v.focus();
  };
  // Keep the editor's selection: buttons never take focus.
  const keep = (e: MouseEvent) => e.preventDefault();
  const btn = (label: string, f: (v: EditorView) => boolean, child: JSX.Element, cls?: string) => (
    <button
      type="button"
      class={cx(s.fmt, cls)}
      aria-label={label}
      title={label}
      onMouseDown={keep}
      onClick={run(f)}
    >
      {child}
    </button>
  );
  return (
    <div class={cx(s.formatBar, props.variant === "panel" && s.panel, props.class)} role="toolbar" aria-label={t("research.format")}>
      {btn(withShortcut(t("shell.command.bold"), "editor.bold"), toggleBold, "B", s.fmtBold)}
      {btn(withShortcut(t("shell.command.italic"), "editor.italic"), toggleItalic, "I", s.fmtItalic)}
      {btn("Heading", toggleHeading, "H")}
      {btn("Bulleted list", toggleBullet, <ListBullets />)}
      {btn("Checklist", toggleTask, <Checklist />)}
      <span class={s.fmtSep} aria-hidden="true" />
      <button type="button" class={s.fmtText} onMouseDown={keep} onClick={run((v) => insertTrigger(v, "@"))}>
        {t("research.cite2")}
      </button>
      <button type="button" class={s.fmtText} onMouseDown={keep} onClick={run((v) => insertTrigger(v, "[["))}>
        {t("research.link")}
      </button>
      <Show when={props.saveState}>
        {(st) => (
          <>
            <span class={s.grow} />
            <span class={s.saved} aria-live="polite">
              <span class={cx(s.savedDot, st() === "saved" && s.savedDotOn)} />
              {st() === "error" ? "Not saved" : st() === "pending" ? "Editing" : "Saved"}
            </span>
          </>
        )}
      </Show>
    </div>
  );
}
