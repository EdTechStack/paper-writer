import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { Dynamic } from "solid-js/web";
import { ProgressDots } from "~/components";
import { slideStep } from "~/design/motion";
import { ChevronLeft } from "~/design/icons";
import type { Route } from "~/shell/router";
import { bootstrap } from "~/shell/stores";
import { DeviceCodeSheet } from "./DeviceCodeSheet";
import { goBack, goNext } from "./nav";
import { initOnboarding, isFixture, onboarding, refreshOnboarding } from "./state";
import { PageCtx } from "./StepLayout";
import { allSteps, dotsFor, prevStepId, resolveStep, stepById } from "./steps";
import { t } from "~/i18n";
import s from "./Onboarding.module.css";

type Page = { id: string; key: number; leaving: boolean };

/** Elements that handle Enter themselves (don't also trigger the primary action). */
const OWN_ENTER = 'button, a[href], textarea, select, [role="radio"], [role="switch"], [role="menuitem"], [role="option"], [contenteditable="true"]';

/** True when a sheet/popover/menu is open above the onboarding stage. */
function overlayOpen(): boolean {
  return !!document.querySelector('[data-overlay-layer]:not([role="tooltip"])');
}

/**
 * Onboarding (Issue 1 §8): bare window (native traffic lights, no sidebar),
 * "‹ Back" at (24, 66), a centered stage that slides horizontally between
 * steps (forward from the right, Back reverses; overview §8 rule 5) and the
 * progress dots 36 px above the bottom edge. Enter = primary, Esc does nothing.
 */
export function OnboardingView(props: { route: Route }) {
  // Start from the persisted state every time the flow opens (first launch,
  // relaunch mid-way, or Settings › "Reset onboarding"); deep links pre-seed it.
  if (!isFixture()) {
    initOnboarding(bootstrap(), true);
    void refreshOnboarding();
  }

  const requested = () => (props.route.kind === "onboarding" ? props.route.step : null);
  const current = createMemo(() => resolveStep(requested(), onboarding)?.id ?? allSteps()[0]?.id ?? "welcome");

  let seq = 0;
  const [pages, setPages] = createSignal<Page[]>([{ id: current(), key: seq, leaving: false }]);
  const els = new Map<number, HTMLDivElement>();
  const primaries = new Map<number, () => void>();

  createEffect(
    on(
      current,
      (id, prev) => {
        if (prev === undefined || id === prev) return;
        const order = allSteps().map((st) => st.id);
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

  const dots = () => dotsFor(current(), onboarding);
  const canBack = () => !!prevStepId(current(), onboarding);

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.isComposing || e.defaultPrevented) return;
      if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if (overlayOpen()) return;
      const t = e.target as HTMLElement | null;
      if (t?.closest?.(OWN_ENTER)) return;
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
    <div class={s.root}>
      <div class={s.dragStrip} data-tauri-drag-region />
      <div class={s.backRow}>
        <Show when={canBack()}>
          <button type="button" class={s.back} onClick={() => goBack(current())}>
            <ChevronLeft size={14} strokeWidth={1.6} />
            <span>{t("shell.onboarding.back")}</span>
          </button>
        </Show>
      </div>
      <div class={s.stage}>
        <For each={pages()}>
          {(page) => {
            const step = stepById(page.id);
            return (
              <div
                ref={(el) => {
                  els.set(page.key, el);
                  onCleanup(() => els.delete(page.key));
                }}
                class={s.page}
                classList={{ [s.leaving!]: page.leaving }}
                aria-hidden={page.leaving || undefined}
                inert={page.leaving || undefined}
              >
                <PageCtx.Provider
                  value={{
                    id: page.id,
                    setPrimary: (run) => (run ? primaries.set(page.key, run) : primaries.delete(page.key)),
                  }}
                >
                  <Show when={step}>
                    {(st) => <Dynamic component={st().component} next={() => goNext(page.id)} back={() => goBack(page.id)} />}
                  </Show>
                </PageCtx.Provider>
              </div>
            );
          }}
        </For>
      </div>
      <div class={s.progress}>
        <ProgressDots count={dots().count} index={dots().index} label={t("shell.onboarding.progress")} />
      </div>
      <DeviceCodeSheet />
    </div>
  );
}
