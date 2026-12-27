/**
 * Citations (Issue 3 §7): 08A view, 08B Edit Entry sheet, sidebar count
 * "Citations 64", deep links 08A / 08B / 08C.
 */
import { lazy } from "solid-js";
import { registerView } from "~/shell/router";
import { registerOverlay } from "~/shell/slots";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { CitationStyleSheetHost } from "./styles/CitationStyleSheet";
import "./styles/screens";
import { installCitationsNavCount, listenCitationEvents } from "./store";

const CitationsView = lazy(() => import("./CitationsView").then((m) => ({ default: m.CitationsView })));
registerView("project:citations", CitationsView);
registerOverlay("citation-style", CitationStyleSheetHost);

listenCitationEvents();
installCitationsNavCount();

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(32);
  return cond();
}

const route = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: ctx.mainProject?.id ?? "demo",
  view: "citations" as const,
});

/** 08A state: RAG selected (inspector), sorted by USED IN (default), no Select mode. */
async function seed08A() {
  const { citationsViewApi } = await import("./CitationsView");
  await until(() => !!citationsViewApi()?.ready() && citationsViewApi()!.rows().length > 0, 8000);
  const api = citationsViewApi();
  if (!api) return;
  api.select("abernathy2020selecting");
  await sleep(300);
  return api;
}

registerScreen("08A", {
  description: "Citations: RAG selected, sorted by Used in",
  route,
  setup: async () => {
    await seed08A();
  },
});

registerScreen("08B", {
  description: "Citations: Edit Entry sheet for Archive (missing pages)",
  route,
  setup: async () => {
    const api = await seed08A();
    api?.select("cresswell2022conditioning");
    api?.editEntry("cresswell2022conditioning");
    await sleep(500);
  },
});

registerScreen("08C", {
  description: "Citations Select mode: Archive + Attention checked (batch bar)",
  route,
  setup: async () => {
    const api = await seed08A();
    api?.setChecked(["cresswell2022conditioning", "ashcombe2017layered"]);
    await sleep(1200); // checkbox fill + mark spring + batch bar settle
  },
});

/** 07S: Citations for a project where nothing is cited yet (the Cited filter is empty). */
registerScreen("07S-citations-empty", {
  description: "States: Citations — nothing cited yet",
  route: (ctx) => ({
    kind: "project",
    projectId: ctx.projects.find((p) => p.title === "Sparse vs. Dense Retrieval: A Survey")?.id ?? ctx.mainProject?.id ?? "demo",
    view: "citations" as const,
  }),
  setup: async () => {
    const { citationsViewApi } = await import("./CitationsView");
    await until(() => !!citationsViewApi()?.ready(), 8000);
    citationsViewApi()?.setFilter("cited");
    await sleep(200);
  },
});

/** 07S: Citations for a project without references (empty Library). */
registerScreen("07S", {
  description: "States — notes, highlights & citations: no references yet",
  route: (ctx) => ({
    kind: "project",
    projectId: ctx.projects.find((p) => p.title === "Exposé: Adaptive Retrieval")?.id ?? ctx.mainProject?.id ?? "demo",
    view: "citations" as const,
  }),
  setup: async () => {
    const { citationsViewApi } = await import("./CitationsView");
    await until(() => !!citationsViewApi()?.ready(), 8000);
    citationsViewApi()?.setFilter("all");
    await sleep(200);
  },
});
