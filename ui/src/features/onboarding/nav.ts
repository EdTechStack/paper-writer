/**
 * Onboarding navigation. The current step lives in the route
 * (`{ kind: "onboarding", step }`, replaced in place so ⌘[ doesn't walk the
 * steps) and is persisted to `Settings.onboarding.step` on every move, so a
 * relaunch resumes exactly there.
 */
import { router } from "~/shell/router";
import { onboarding, saveOnboarding } from "./state";
import { nextStepId, prevStepId } from "./steps";

export function goTo(id: string) {
  router.navigate({ kind: "onboarding", step: id }, { replace: true });
  void saveOnboarding({ step: id });
}

export function goNext(from: string) {
  const id = nextStepId(from, onboarding);
  if (id) goTo(id);
}

export function goBack(from: string) {
  const id = prevStepId(from, onboarding);
  if (id) goTo(id);
}

/** Mark onboarding done and leave to the projects home. */
export async function finishOnboarding() {
  await saveOnboarding({ done: true, step: null });
  router.reset({ kind: "home", filter: "all" });
}
