import { createMemo, Show } from "solid-js";
import { Dynamic } from "solid-js/web";
import { Stage } from "~/components/Stage";
import { t } from "~/i18n";
import type { Route } from "~/shell/router";
import { bootstrap } from "~/shell/stores";
import { DeviceCodeSheet } from "./DeviceCodeSheet";
import { goBack, goNext } from "./nav";
import { initOnboarding, isFixture, onboarding, refreshOnboarding } from "./state";
import { allSteps, dotsFor, prevStepId, resolveStep, stepById } from "./steps";
import s from "./Onboarding.module.css";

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

  const dots = () => dotsFor(current(), onboarding);
  const canBack = () => !!prevStepId(current(), onboarding);

  return (
    <Stage
      current={current()}
      order={allSteps().map((st) => st.id)}
      classes={{
        root: s.root!,
        dragStrip: s.dragStrip!,
        backRow: s.backRow!,
        back: s.back!,
        stage: s.stage!,
        page: s.page!,
        leaving: s.leaving!,
        progress: s.progress!,
      }}
      back={canBack() ? { onClick: () => goBack(current()) } : null}
      dots={{ count: dots().count, index: dots().index, label: t("shell.onboarding.progress") }}
      renderPage={(id) => {
        const step = stepById(id);
        return (
          <Show when={step}>
            {(st) => <Dynamic component={st().component} next={() => goNext(id)} back={() => goBack(id)} />}
          </Show>
        );
      }}
    >
      <DeviceCodeSheet />
    </Stage>
  );
}
