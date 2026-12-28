/** Deep links for New Project: 18F–18M and the 18L states. */
import { registerScreen } from "~/shell/screens";
import { freezeInstalls, installScreenComponents, seedInstallsForScreen, type InstallPhase } from "./installs";
import { prepareNewProjectForScreens, seedNewProject, setFlowFontPopoverForScreen, setFlowNarrowForScreen } from "./store";
import type { Answers, Changed, StepId } from "./model";

const LIVE_TYPST = ["typst-engine", "fonts-thesis", "styles-csl", "template:uni-ms-thesis"];
const MB = 1_000_000;

const NEW_PROJECT_ROUTE = { kind: "new-project" as const };

type Seed = {
  answers?: Partial<Answers>;
  changed?: Changed;
  step?: StepId;
  source?: string | null;
};

async function seedLiveTypst(seed: Seed, components: string[] = LIVE_TYPST) {
  await installScreenComponents(components);
  const ctx = await prepareNewProjectForScreens();
  if (!ctx) return;
  seedNewProject({
    ctx,
    step: seed.step,
    changed: seed.changed,
    source: seed.source,
    answers: {
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "master",
      kind: "masters-thesis",
      ...seed.answers,
    },
  });
}

async function seedLatex(seed: Seed, installs: Record<string, InstallPhase>) {
  seedInstallsForScreen(installs);
  const ctx = await prepareNewProjectForScreens();
  if (!ctx) return;
  seedNewProject({
    ctx,
    step: seed.step,
    changed: seed.changed,
    source: seed.source,
    answers: {
      engine: "latex",
      templateId: "latex-thesis",
      templateVariant: "master",
      kind: "masters-thesis",
      ...seed.answers,
    },
  });
}

registerScreen("18F", {
  description: "New Project — What are you writing? (kind cards, sample title page)",
  route: NEW_PROJECT_ROUTE,
  setup: () => seedLiveTypst({ step: "kind", answers: { title: "" } }),
});

registerScreen("18G", {
  description: "New Project — What is it about? (title, English, German abstract, due date, page limit)",
  route: NEW_PROJECT_ROUTE,
  setup: () =>
    seedLiveTypst({
      step: "about",
      answers: {
        title: "When to Retrieve",
        due: "2027-02-14",
        pageLimit: 80,
        abstractGerman: true,
      },
    }),
});

registerScreen("18H", {
  description: "New Project — How do you want to write? (Typst / LaTeX with the same sentence)",
  route: NEW_PROJECT_ROUTE,
  setup: () => seedLiveTypst({ step: "engine", answers: { title: "When to Retrieve" } }),
});

registerScreen("18I", {
  description: "New Project — Which template? (pictures, scrolling)",
  route: NEW_PROJECT_ROUTE,
  setup: () => seedLiveTypst({ step: "template", answers: { title: "When to Retrieve" } }),
});

registerScreen("18M", {
  description: "New Project — Which font, which parts? (typical fonts, size, parts)",
  route: NEW_PROJECT_ROUTE,
  setup: () =>
    seedLiveTypst({
      step: "fonts",
      answers: {
        title: "When to Retrieve",
        parts: ["abstract", "list-of-figures", "declaration"],
      },
    }),
});

registerScreen("18M-fonts", {
  description: "New Project — Which font, which parts? with the font list open",
  route: NEW_PROJECT_ROUTE,
  setup: async () => {
    setFlowFontPopoverForScreen(true);
    await seedLiveTypst({ step: "fonts", answers: { title: "When to Retrieve" } });
  },
});

registerScreen("18J", {
  description: "New Project — How do you cite? (style picker, template default, writes nothing)",
  route: NEW_PROJECT_ROUTE,
  setup: () => seedLiveTypst({ step: "cite", answers: { title: "When to Retrieve" } }),
});

registerScreen("18K", {
  description: "New Project — Where is it kept? (folder, GitHub backup, all installed)",
  route: NEW_PROJECT_ROUTE,
  setup: () => seedLiveTypst({ step: "where", answers: { title: "When to Retrieve" } }),
});

registerScreen("18L", {
  description: "New Project state — LaTeX still downloading, ready-made picture",
  route: () => {
    freezeInstalls();
    return NEW_PROJECT_ROUTE;
  },
  setup: () =>
    seedLatex(
      { step: "where", answers: { title: "When to Retrieve" }, changed: {} },
      { tex: { status: "downloading", bytes: 110 * MB, total: 206 * MB } },
    ),
});

registerScreen("18L-offline", {
  description: "New Project state — offline: LaTeX not downloaded yet",
  route: () => {
    freezeInstalls();
    return NEW_PROJECT_ROUTE;
  },
  setup: () =>
    seedLatex(
      { step: "where", answers: { title: "When to Retrieve" } },
      { tex: { status: "offline", bytes: 0, total: 206 * MB } },
    ),
});

registerScreen("18L-changed", {
  description: "New Project state — an answer changed by itself (Paper → Plain report marked changed)",
  route: () => {
    freezeInstalls();
    return NEW_PROJECT_ROUTE;
  },
  setup: async () => {
    await seedLiveTypst(
      {
        step: "where",
        answers: {
          title: "When to Retrieve",
          kind: "paper",
          templateId: "plain-report",
          templateVariant: null,
        },
        changed: { template: true },
      },
      ["typst-engine", "fonts-thesis", "styles-csl"],
    );
  },
});

registerScreen("18L-narrow", {
  description: "New Project state — narrow 1100 px, opened from the gallery at step 2",
  route: () => {
    freezeInstalls();
    return NEW_PROJECT_ROUTE;
  },
  setup: async () => {
    setFlowNarrowForScreen(true);
    await seedLiveTypst({
      step: "about",
      source: "Templates",
      answers: { title: "", abstractGerman: false, language: "en" },
    });
  },
});

registerScreen("18L-style", {
  description: "New Project state — template sets the style: step 6 left out, six dots, ACL style chip",
  route: () => {
    freezeInstalls();
    return NEW_PROJECT_ROUTE;
  },
  setup: () =>
    seedLatex(
      {
        step: "template",
        answers: {
          title: "When to Retrieve",
          kind: "paper",
          templateId: "acl-paper",
          templateVariant: null,
        },
      },
      {},
    ),
});

/** Dev measurement: click → new page on the warm Typst engine (median of 5). */
registerScreen("perf-new-project-preview", {
  description: "Perf: New Project click → new page, Typst warm, median of 5",
  route: NEW_PROJECT_ROUTE,
  setup: async () => {
    await seedLiveTypst({ step: "kind", answers: { title: "" } });
    const { runNewProjectPerf } = await import("./measure");
    setTimeout(() => void runNewProjectPerf(), 0);
  },
});
