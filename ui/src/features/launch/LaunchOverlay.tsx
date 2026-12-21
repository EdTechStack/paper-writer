import { createSignal, Show } from "solid-js";
import { animate, fade, reducedMotion } from "~/design/motion";
import { createPresence } from "~/components/lib/presence";
import { pickQuote, QUOTES, type Quote } from "./quotes";
import { t } from "~/i18n";
import s from "./LaunchOverlay.module.css";

const [visible, setVisible] = createSignal(false);
const [quote, setQuote] = createSignal<Quote>(QUOTES[0]!);
/** Deep link 00A: the design's frame, loader parked where Paper draws it. */
const [still, setStill] = createSignal(false);

export function showLaunch(opts: { still?: boolean; quote?: Quote } = {}) {
  setQuote(opts.quote ?? pickQuote());
  setStill(!!opts.still);
  setVisible(true);
}

export function hideLaunch() {
  setVisible(false);
}

export const launchVisible = visible;

/** 00A launch screen: stacked-sheets glyph, a writing quote, indeterminate loader. */
export function LaunchOverlay() {
  const presence = createPresence(visible, {
    enter: (el) => animate(el, { opacity: [0, 1] }, fade.base),
    // Fade out with fade.base and a slight scale up (Issue 1 §7.1).
    exit: (el) => animate(el, reducedMotion() ? { opacity: 0 } : { opacity: 0, scale: 1.01 }, fade.base),
  });
  return (
    <Show when={presence.mounted()}>
      <div ref={presence.ref} class={s.launch} role="status" aria-label={t("shell.launch.starting")} data-tauri-drag-region>
        <div class={s.lights} data-tauri-drag-region />
        <div class={s.flex} data-tauri-drag-region />
        <div class={s.center} data-tauri-drag-region>
          <SheetsGlyph />
          <blockquote class={s.quote}>“{quote().text}”</blockquote>
          <div class={s.author}>{quote().author}</div>
        </div>
        <div class={s.flex} data-tauri-drag-region />
        <div class={s.footer}>
          <div class={s.track} aria-hidden="true">
            <div class={s.sweep} classList={{ [s.still!]: still() || reducedMotion() }} />
          </div>
          <div class={s.name}>{t("shell.launch.name")}</div>
        </div>
      </div>
    </Show>
  );
}

/** 88×72 stacked sheets (Paper 00A). */
function SheetsGlyph() {
  return (
    <svg class={s.glyph} width="88" height="72" viewBox="0 0 88 72" aria-hidden="true">
      <path d="M44 66 L84 50 L44 34 L4 50 Z" fill="var(--c-bg)" stroke="var(--c-launch-sheet-line)" />
      <path d="M44 58 L84 42 L44 26 L4 42 Z" fill="var(--c-bg)" stroke="var(--c-launch-sheet-line)" />
      <path d="M44 50 L84 34 L44 18 L4 34 Z" fill="var(--c-bg)" stroke="var(--c-launch-sheet-line)" />
      <path d="M44 34 L84 18 L44 2 L4 18 Z" fill="var(--c-launch-sheet-top)" stroke="var(--c-accent-tint-1)" stroke-width="1.2" />
      <path d="M26 17 L48 8.2 M30 19 L58 7.8 M34 21 L50 14.6" fill="none" stroke="var(--c-accent-tint-1)" stroke-linecap="round" />
    </svg>
  );
}
