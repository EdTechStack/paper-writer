/**
 * Reading queue (Issue 3 §4, 01D) and reading-time tracking for the reader.
 * Imported once for its side effects (see `main.tsx`).
 */
import { lazy } from "solid-js";
import { registerView } from "~/shell/router";
import { registerScreen } from "~/shell/screens";
import { whenMounted } from "~/features/reader/api";

registerView(
  "project:reading",
  lazy(() => import("./ReadingView").then((m) => ({ default: m.ReadingView }))),
);

registerScreen("01D", {
  description: "Reading queue: in progress + up next, inspector on the RAG paper",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "reading" }),
  setup: () => whenMounted("reading"),
});

/** Project of the demo whose Reading queue has nothing in progress and no To Read papers. */
function projectByTitle(ctx: { projects: { id: string; title: string }[] }, title: string, fallback?: string) {
  return ctx.projects.find((p) => p.title === title)?.id ?? fallback ?? "demo";
}

registerScreen("01S-reading-empty", {
  description: "States: Reading — nothing in progress, To Read empty",
  route: (ctx) => ({
    kind: "project",
    projectId: projectByTitle(ctx, "Sparse vs. Dense Retrieval: A Survey", ctx.mainProject?.id),
    view: "reading",
  }),
  setup: () => whenMounted("reading"),
});
