import { ONBOARDING_STEPS } from "..";
import { componentIdsFor, templateFor } from "../state";
import { defineSteps, dotsFor, insertStep, nextStepId, prevStepId, resolveStep, visibleSteps, type OnboardingStep } from "../steps";

const ids = (list: OnboardingStep[]) => list.map((s) => s.id);

describe("onboarding step registry", () => {
  beforeEach(() => defineSteps(ONBOARDING_STEPS));

  it("has 7 visible steps (dots) in Issue 1", () => {
    expect(visibleSteps({})).toHaveLength(7);
    expect(dotsFor("welcome", {})).toEqual({ count: 7, index: 0 });
    expect(dotsFor("all-set", {})).toEqual({ count: 7, index: 6 });
  });

  it("hides 11F when versions stay on this Mac or the user decides later", () => {
    expect(ids(visibleSteps({ backupChoice: "local" }))).not.toContain("github-connected");
    expect(ids(visibleSteps({ decidedLater: true }))).not.toContain("github-connected");
    expect(nextStepId("version-control", { backupChoice: "local" })).toBe("all-set");
    expect(nextStepId("version-control", { backupChoice: "github" })).toBe("github-connected");
    expect(prevStepId("all-set", { backupChoice: "local" })).toBe("version-control");
    expect(dotsFor("all-set", { backupChoice: "local" })).toEqual({ count: 6, index: 5 });
  });

  it("resolves persisted (possibly stale) step ids", () => {
    expect(resolveStep("installing", {})?.id).toBe("installing");
    // 11F persisted, then the choice became "local": resume at the next visible step.
    expect(resolveStep("github-connected", { backupChoice: "local" })?.id).toBe("all-set");
    expect(resolveStep("nope", {})?.id).toBe("welcome");
    expect(resolveStep(null, {})?.id).toBe("welcome");
  });

  it("installs the right components and picks the right first template per engine", () => {
    expect(componentIdsFor("typst", null)).toEqual(["typst-engine", "fonts-thesis", "styles-csl"]);
    expect(componentIdsFor("latex", null)).toEqual(["fonts-thesis", "tex", "template:latex-thesis"]);
    expect(componentIdsFor("both", null)).toContain("tex");
    expect(templateFor(null, "master", "latex")).toEqual({ templateId: "latex-thesis", templateVariant: "master" });
    expect(templateFor(null, "bachelor", "latex")).toEqual({ templateId: "latex-thesis", templateVariant: "bachelor" });
    expect(templateFor(null, "master", "typst")).toEqual({ templateId: "plain-report", templateVariant: null });
  });

  it("lets Issue 3 insert step 7 before 11G (8 dots)", () => {
    const Dummy = () => null;
    insertStep({ id: "import-library", component: Dummy, canSkip: true, isVisible: () => true }, { before: "all-set" });
    const visible = ids(visibleSteps({}));
    expect(visible).toHaveLength(8);
    expect(visible.slice(-3)).toEqual(["github-connected", "import-library", "all-set"]);
    expect(nextStepId("github-connected", {})).toBe("import-library");
    expect(dotsFor("all-set", {})).toEqual({ count: 8, index: 7 });
  });
});
