/**
 * First-run onboarding (Issue 1 §8, artboards 11A–11G). Importing this module
 * registers the step registry, the `onboarding` route view and the 11A–11G
 * deep links. The shell routes to `{ kind: "onboarding", step }` at boot while
 * `Settings.onboarding.done` is false (resuming at the persisted step).
 */
import { registerView } from "~/shell/router";
import { OnboardingView } from "./Onboarding";
import { registerOnboardingScreens } from "./screens";
import { defineSteps, insertStep, type OnboardingStep } from "./steps";
import { AboutYou } from "./steps/AboutYou";
import { AllSet } from "./steps/AllSet";
import { BringYourPapers } from "./steps/BringYourPapers";
import { GithubConnected } from "./steps/GithubConnected";
import { Installing } from "./steps/Installing";
import { VersionControl } from "./steps/VersionControl";
import { Welcome } from "./steps/Welcome";
import { WritingEngine } from "./steps/WritingEngine";

const always = () => true;

/** The Issue 1 flow (7 visible steps). Issue 3 inserts "import-library" before "all-set" (see steps.ts). */
export const ONBOARDING_STEPS: OnboardingStep[] = [
  { id: "welcome", component: Welcome, canSkip: false, isVisible: always },
  { id: "about-you", component: AboutYou, canSkip: true, isVisible: always },
  { id: "writing-engine", component: WritingEngine, canSkip: false, isVisible: always },
  { id: "installing", component: Installing, canSkip: true, isVisible: always },
  { id: "version-control", component: VersionControl, canSkip: true, isVisible: always },
  {
    id: "github-connected",
    component: GithubConnected,
    canSkip: false,
    // Hidden once the user keeps versions only on this Mac or decides later.
    isVisible: (s) => s.backupChoice !== "local" && !s.decidedLater,
  },
  // ← Issue 3: { id: "import-library", … } goes here (insertStep(…, { before: "all-set" })).
  { id: "all-set", component: AllSet, canSkip: false, isVisible: always },
];

defineSteps(ONBOARDING_STEPS);
// Issue 3 §2.5: step 7 "Bring your papers" (11P), before 11G.
insertStep({ id: "import-library", component: BringYourPapers, canSkip: true, isVisible: always }, { before: "all-set" });
registerView("onboarding", OnboardingView as never);
registerOnboardingScreens();

export { insertStep } from "./steps";
export { onboarding } from "./state";
