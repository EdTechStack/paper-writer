/**
 * Onboarding step registry (Issue 1 §8.1). The flow is data: an ordered list
 * of `{ id, component, canSkip, isVisible(state) }`. Progress dots count the
 * *visible* steps, navigation walks the visible steps, and the persisted
 * `Settings.onboarding.step` is a step id.
 *
 * ── Insertion slot for Issue 3 ("Bring your papers", step 7) ────────────────
 * Issue 3 registers its step at import time, between 11F and 11G:
 *
 *   insertStep({ id: "import-library", component: BringYourPapers, canSkip: true,
 *                isVisible: () => true }, { before: "all-set" });
 *
 * and sets `onboarding.library = { imported, source }` so 11G can show
 * "214 papers imported from Zotero". Nothing else in the flow changes; the
 * dots grow from 7 to 8 as in the design.
 */
import type { Component } from "solid-js";
import type { OnboardingData } from "./state";

export type StepProps = {
  /** Go to the next visible step (persists the new position). */
  next: () => void;
  /** Go to the previous visible step. */
  back: () => void;
};

export type OnboardingStep = {
  id: string;
  component: Component<StepProps>;
  /** The step offers a way to move on without answering ("I'll do this later", "Decide later"). */
  canSkip: boolean;
  isVisible: (state: OnboardingState) => boolean;
};

/** What `isVisible` sees (a subset of the store, so tests can pass plain objects). */
export type OnboardingState = Partial<
  Pick<OnboardingData, "backupChoice" | "decidedLater" | "match" | "account" | "pendingRepo" | "library">
>;

const steps: OnboardingStep[] = [];

/** Replace the registry (the feature's `index.ts` calls this once; tests use it too). */
export function defineSteps(list: OnboardingStep[]) {
  steps.splice(0, steps.length, ...list);
}

/** Add a step relative to an existing one (Issue 3 slot, see above). Re-registering an id replaces it. */
export function insertStep(step: OnboardingStep, at: { before?: string; after?: string } = {}) {
  const existing = steps.findIndex((s) => s.id === step.id);
  if (existing >= 0) steps.splice(existing, 1);
  let i = steps.length;
  if (at.before) {
    const b = steps.findIndex((s) => s.id === at.before);
    if (b >= 0) i = b;
  } else if (at.after) {
    const a = steps.findIndex((s) => s.id === at.after);
    if (a >= 0) i = a + 1;
  }
  steps.splice(i, 0, step);
}

export function allSteps(): readonly OnboardingStep[] {
  return steps;
}

export function stepById(id: string): OnboardingStep | undefined {
  return steps.find((s) => s.id === id);
}

export function visibleSteps(state: OnboardingState): OnboardingStep[] {
  return steps.filter((s) => s.isVisible(state));
}

/**
 * The step to show for a (possibly persisted, possibly stale) id: the step
 * itself when visible, else the next visible step after it, else the first.
 */
export function resolveStep(id: string | null | undefined, state: OnboardingState): OnboardingStep | undefined {
  const visible = visibleSteps(state);
  if (!id) return visible[0];
  if (visible.some((s) => s.id === id)) return stepById(id);
  const at = steps.findIndex((s) => s.id === id);
  if (at >= 0) {
    const after = steps.slice(at + 1).find((s) => s.isVisible(state));
    if (after) return after;
  }
  return visible[0];
}

export function nextStepId(id: string, state: OnboardingState): string | null {
  const at = steps.findIndex((s) => s.id === id);
  return steps.slice(at + 1).find((s) => s.isVisible(state))?.id ?? null;
}

export function prevStepId(id: string, state: OnboardingState): string | null {
  const at = steps.findIndex((s) => s.id === id);
  if (at <= 0) return null;
  return [...steps.slice(0, at)].reverse().find((s) => s.isVisible(state))?.id ?? null;
}

/** Progress dots: `{ count, index }` over the visible steps. */
export function dotsFor(id: string, state: OnboardingState): { count: number; index: number } {
  const visible = visibleSteps(state);
  return { count: visible.length, index: Math.max(0, visible.findIndex((s) => s.id === id)) };
}
