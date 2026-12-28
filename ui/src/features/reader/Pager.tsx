import { t } from "~/i18n";
/**
 * Floating pager pill "‹ 4 / 19 › · − 110% +" (02A bottom of the column; 03H
 * pane variant). Clicking the number (or pressing G anywhere in the reader)
 * turns it into a page field: type a number, ↩ jumps, Esc cancels. The pill is
 * the shared 36 px bottom bar (05a rule 7); zoom lives here, not in the toolbar.
 */
import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { cx, IconButton, ZoomValue } from "~/components";
import bottom from "~/components/BottomBar.module.css";
import { ChevronLeftSmall, ChevronRightSmall } from "~/design/icons";
import { matchCommand, withShortcut } from "~/shell/shortcuts";
import { blockedTarget } from "./keyTarget";
import s from "./PdfView.module.css";

/** Zoom controls after the divider (reader and 03H pane share this layout). */
export type PagerZoom = {
  /** Shown value in percent. */
  percent: number;
  onOut: () => void;
  onIn: () => void;
  /** Typed value in percent (the owner clamps it). */
  onSet: (percent: number) => void;
  outDisabled?: boolean;
  inDisabled?: boolean;
  /** Accessible names; the pane and the reader differ. */
  outLabel?: string;
  inLabel?: string;
};

export type PagerProps = {
  variant: "reader" | "pane";
  /** 0-based. */
  page: number;
  count: number;
  onGo: (page: number) => void;
  zoom?: PagerZoom;
};

/** Parse "12" → 11 (0-based), clamped; `null` for garbage. */
export function parsePageInput(v: string, count: number): number | null {
  const n = Number.parseInt(v.trim(), 10);
  if (!Number.isFinite(n)) return null;
  return Math.max(0, Math.min(count - 1, n - 1));
}

export function Pager(props: PagerProps) {
  const [editing, setEditing] = createSignal(false);
  let input: HTMLInputElement | undefined;

  const open = () => {
    setEditing(true);
    queueMicrotask(() => {
      input?.focus();
      input?.select();
    });
  };
  onMount(() => {
    if (props.variant !== "reader") return;
    const onKey = (e: KeyboardEvent) => {
      if (blockedTarget(e.target)) return;
      if (matchCommand(e, "reader") !== "reader.go-to-page") return;
      e.preventDefault();
      open();
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const submit = () => {
    const p = parsePageInput(input?.value ?? "", props.count);
    setEditing(false);
    if (p !== null) props.onGo(p);
  };

  return (
    <div
      class={cx(bottom.bar, bottom.line, bottom.center, props.variant === "reader" && bottom.windowLine, s.pager)}
      role="toolbar"
      aria-label={t("research.pages")}
    >
      <IconButton
        variant="nav"
        label={t("research.previousPage")}
        icon={<ChevronLeftSmall size={14} />}
        disabled={props.page <= 0}
        onClick={() => props.onGo(props.page - 1)}
      />
      <Show
        when={editing()}
        fallback={
          <button type="button" class={s.pagerLabel} title={withShortcut(t("research.goToPage"), "reader.go-to-page")} onClick={open}>
            {props.page + 1} <span class={s.pagerTotal}>/ {props.count}</span>
          </button>
        }
      >
        <input
          ref={input}
          class={s.pagerInput}
          inputmode="numeric"
          aria-label={t("research.goToPage")}
          value={String(props.page + 1)}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
            else if (e.key === "Escape") setEditing(false);
            e.stopPropagation();
          }}
          onBlur={() => setEditing(false)}
        />
      </Show>
      <IconButton
        variant="nav"
        label={t("research.nextPage")}
        icon={<ChevronRightSmall size={14} />}
        disabled={props.page >= props.count - 1}
        onClick={() => props.onGo(props.page + 1)}
      />
      <Show when={props.zoom}>
        {(zoom) => (
          <>
            <span class={s.pagerDivider} aria-hidden="true" />
            <span class={s.pagerZoom}>
              <button type="button" aria-label={zoom().outLabel ?? t("research.zoomOut")} disabled={zoom().outDisabled} onClick={zoom().onOut}>
                −
              </button>
              <ZoomValue class={s.pagerZoomValue} percent={zoom().percent} label={t("research.zoomLevel")} onSet={zoom().onSet} />
              <button type="button" aria-label={zoom().inLabel ?? t("research.zoomIn")} disabled={zoom().inDisabled} onClick={zoom().onIn}>
                +
              </button>
            </span>
          </>
        )}
      </Show>
    </div>
  );
}
