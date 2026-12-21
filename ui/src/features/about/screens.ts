/**
 * Deep links 13A–13D (`.context/screens/07`). 13C/13D open the sheets over the
 * demo manuscript; 13A/13B render the small windows on the presentation stage.
 */
import { frame, registerScreen } from "~/shell/screens";
import { MANUSCRIPT_NAV } from "~/shell/devScreens";
import { setProjectNav } from "~/shell/projectNav";
import { openLatexBasics, openTypstBasics } from "./BasicsSheet";
import { showInfoStage } from "./InfoStage";

export function registerAboutScreens() {
  registerScreen("13A", {
    description: "About Paper Writer, window 300×294",
    route: { kind: "home", filter: "all" },
    setup: () => showInfoStage({ window: "about" }),
  });

  registerScreen("13A-notex", {
    description: "About Paper Writer, LaTeX not installed",
    route: { kind: "home", filter: "all" },
    setup: () => showInfoStage({ window: "about", texMissing: true }),
  });

  registerScreen("13B", {
    description: "Acknowledgements, own window 780×560",
    route: { kind: "home", filter: "all" },
    setup: () => showInfoStage({ window: "acknowledgements", select: "DM Sans" }),
  });

  registerScreen("13C", {
    description: "Typst Basics sheet over the manuscript",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
    setup: async () => {
      setProjectNav(MANUSCRIPT_NAV());
      await frame();
      openTypstBasics();
    },
  });

  registerScreen("13D", {
    description: "LaTeX Basics sheet over the LaTeX manuscript",
    route: (ctx) => ({
      kind: "project",
      projectId: (ctx.projects.find((p) => p.engine === "latex") ?? ctx.mainProject)?.id ?? "demo",
      view: "manuscript",
    }),
    setup: async () => {
      await frame();
      openLatexBasics();
    },
  });
}
