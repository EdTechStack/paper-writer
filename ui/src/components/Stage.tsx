/**
 * Shared step frame (Issue 1 onboarding 11A–11G, Issue 11 New Project 18F–18K):
 * bare window with a drag strip, Back row, pages that slide horizontally
 * (forward from the right, Back reverses), optional Close, footer and progress
 * dots. Each flow brings its own layout classes; Enter triggers the current
 * page's primary action.
 */
import { createContext, createEffect, createSignal, For, on, onCleanup, onMount, Show, useContext, type JSX } from "solid-js";
import { slideStep } from "~/design/motion";
import { ChevronLeft, Close } from "~/design/icons";
import { t } from "~/i18n";
import { ProgressDots } from "./ProgressDots";
import { cx } from "./lib/overlay";

/** Provided by the stage for each rendered page. */
export type PageContext = {
  id: string;
  /** Register the step's primary action (Enter triggers it); `null` while disabled/busy. */
  setPrimary: (run: (() => void) | null) => void;
};

export const PageCtx = createContext<PageContext>();

/** An answer that is already chosen: Enter has nothing left to do there, so it continues. */
const CHOSEN = '[role="radio"][aria-checked="true"]';

/** Elements that handle Enter themselves (don't also trigger the primary action). */
const OWN_ENTER =
  'button, a[href], textarea, select, [role="radio"], [role="switch"], [role="menuitem"], [role="option"], [contenteditable="true"]';

/** True when a sheet/popover/menu is open above the stage. */
export function overlayOpen(): boolean {
  return !!document.querySelector('[data-overlay-layer]:not([role="tooltip"])');
}

export type StageClasses = {
  root: string;
  dragStrip: string;
  backRow: string;
  back: string;
  stage: string;
  page: string;
  leaving: string;
  progress: string;
};

export type StageProps = {
  /** Current page id (drives the slide direction against `order`). */
  current: string;
  /** Page ids in reading order (direction of the slide). */
  order: readonly string[];
  classes: StageClasses;
  renderPage: (id: string) => JSX.Element;
  /** Back button; omit/null hides it. */
  back?: { onClick: () => void; label?: string } | null;
  /** Close button; omit/null hides it. */
  close?: { onClick: () => void; label?: string; class?: string };
  dots?: { count: number; index: number; label?: string } | null;
  /** Fixed footer outside the sliding pages (New Project actions). */
  footer?: JSX.Element;
  footerClass?: string;
  /** Extra fixed elements (onboarding DeviceCodeSheet). */
  children?: JSX.Element;
  /** Dev-only data attributes on the root (e.g. `data-narrow` for 18L-narrow). */
  rootData?: Record<string, string | undefined>;
};

type Page = { id: string; key: number; leaving: boolean };

/** Use the page context of the current stage page (StepLayout registers Enter here). */
export function usePage() {
  return useContext(PageCtx);
}

export function Stage(props: StageProps) {
  let seq = 0;
  const [pages, setPages] = createSignal<Page[]>([{ id: props.current, key: seq, leaving: false }]);
  const els = new Map<number, HTMLDivElement>();
  const primaries = new Map<number, () => void>();

  createEffect(
    on(
      () => props.current,
      (id, prev) => {
        if (prev === undefined || id === prev) return;
        const order = props.order;
        const dir: 1 | -1 = order.indexOf(id) >= order.indexOf(prev) ? 1 : -1;
        const key = ++seq;
        // Interrupt: pages still leaving from an earlier move go away now;
        // the visible page leaves from wherever it currently is.
        const visible = pages().find((p) => !p.leaving);
        setPages([...(visible ? [{ ...visible, leaving: true }] : []), { id, key, leaving: false }]);
        queueMicrotask(() => {
          const incoming = els.get(key);
          const outgoing = visible ? els.get(visible.key) : undefined;
          if (!incoming) return;
          const anim = slideStep(incoming, outgoing, dir);
          const done = () => setPages((ps) => ps.filter((p) => !p.leaving || p.key > key));
          anim.finished.then(done, done);
        });
      },
      { defer: false },
    ),
  );

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.isComposing || e.defaultPrevented) return;
      if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if (overlayOpen()) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest?.(OWN_ENTER) && !target.closest(CHOSEN)) return;
      const page = pages().find((p) => !p.leaving);
      const run = page && primaries.get(page.key);
      if (!run) return;
      e.preventDefault();
      run();
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  return (
    <div class={props.classes.root} {...props.rootData}>
      <div class={props.classes.dragStrip} data-tauri-drag-region />
      <Show when={props.back || props.close}>
        <div class={props.classes.backRow}>
          <Show when={props.back}>
            {(back) => (
              <button type="button" class={props.classes.back} onClick={() => back().onClick()}>
                <ChevronLeft size={14} strokeWidth={1.6} />
                <span>{back().label ?? t("shell.onboarding.back")}</span>
              </button>
            )}
          </Show>
          <Show when={props.close}>
            {(close) => (
              <button
                type="button"
                class={cx(close().class)}
                aria-label={close().label ?? t("common.close")}
                title={close().label ?? t("common.close")}
                onClick={() => close().onClick()}
              >
                <Close size={12} strokeWidth={1.7} />
              </button>
            )}
          </Show>
        </div>
      </Show>
      <div class={props.classes.stage}>
        <For each={pages()}>
          {(page) => (
            <div
              ref={(el) => {
                els.set(page.key, el);
                onCleanup(() => els.delete(page.key));
              }}
              class={props.classes.page}
              classList={{ [props.classes.leaving]: page.leaving }}
              aria-hidden={page.leaving || undefined}
              inert={page.leaving || undefined}
            >
              <PageCtx.Provider
                value={{
                  id: page.id,
                  setPrimary: (run) => (run ? primaries.set(page.key, run) : primaries.delete(page.key)),
                }}
              >
                {props.renderPage(page.id)}
              </PageCtx.Provider>
            </div>
          )}
        </For>
      </div>
      <Show when={props.footer}>
        <div class={props.footerClass}>{props.footer}</div>
      </Show>
      <Show when={props.dots}>
        {(dots) => (
          <div class={props.classes.progress}>
            <ProgressDots
              count={dots().count}
              index={dots().index}
              label={dots().label ?? t("shell.onboarding.progress")}
            />
          </div>
        )}
      </Show>
      {props.children}
    </div>
  );
}
