/** Document Settings (Issue 2 §6, Issue 2b §B6–§B9, artboard 04A). Imported once at startup (`main.tsx`). */
import { lazy } from "solid-js";
import { call, commands } from "~/ipc/client";
import { registerView, router } from "~/shell/router";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { writeSession } from "~/features/write/session";

registerView(
  "project:frontmatter",
  lazy(() => import("./FrontMatterView")),
);

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** Wait for the Document Settings form to mount (the LaTeX deep links create/route first). */
async function until(ready: () => boolean, ms = 10000) {
  const start = performance.now();
  while (!ready() && performance.now() - start < ms) await sleep(30);
}

/** The demo LaTeX Thesis project for 04A-tex: reuse it, else create it through the normal IPC. */
async function latexThesisProject(ctx: ScreenContext): Promise<string | null> {
  const title = "When to Retrieve: Adaptive Retrieval for Grounded Language Generation";
  const existing = ctx.projects.find((p) => p.engine === "latex" && p.title === title);
  if (existing) return existing.id;
  const templates = await call(commands.templatesList());
  const template = templates.ok
    ? (templates.data.find((t) => t.id === "latex-thesis") ?? templates.data.find((t) => t.id === "latex-blank"))
    : undefined;
  if (!template) return ctx.projects.find((p) => p.engine === "latex")?.id ?? null;
  const created = await call(
    commands.projectsCreate({
      title,
      kind: "masters-thesis",
      engine: "latex",
      template_id: template.id,
      template_variant: template.variant,
      field: null,
      due: null,
      language: "en",
      location: null,
      github: null,
    }),
  );
  return created.ok ? created.data.id : (ctx.projects.find((p) => p.engine === "latex")?.id ?? null);
}

async function openLatexThesis(ctx: ScreenContext, code: "04A-tex" | "04A-tex-shell-escape") {
  const projectId = await latexThesisProject(ctx);
  if (!projectId) return;
  router.reset({ kind: "project", projectId, view: "frontmatter" });
  await until(() => !!document.querySelector("[data-row=list-of-figures]"));
  // The design's 2-up preview shows the compiled pages: kick off the first build
  // (it finishes while the form scrolls into place).
  void call(commands.engineCompile(projectId));
  if (code === "04A-tex") {
    document.querySelector("[data-row=list-of-figures]")?.closest("section")?.scrollIntoView({ block: "start" });
    const { requestPartClick } = await import("./FrontMatterView");
    requestPartClick("list-of-figures", { hold: true, spread: true });
    return;
  }
  await until(() => !!document.getElementById("fm-compiler"));
  document.getElementById("fm-compiler")?.scrollIntoView({ block: "start" });
  const { requestShellEscapeConfirm } = await import("./CompilerSection");
  requestShellEscapeConfirm();
}

/** The demo seminar paper (a foreign LaTeX `article`, not built on our template). */
function latexForeignProject(ctx: ScreenContext) {
  return (
    ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report") ??
    ctx.projects.find((p) => p.engine === "latex")
  );
}

async function openLatexForeign(ctx: ScreenContext) {
  const project = latexForeignProject(ctx);
  if (!project) return;
  router.reset({ kind: "project", projectId: project.id, view: "frontmatter" });
  await until(() => !!document.querySelector("[data-row=main-text]"));
  // The design's 2-up preview shows the compiled pages: kick off the first build.
  void call(commands.engineCompile(project.id));
  // Title page at the top, the detected parts directly below it in view.
  document.querySelector("[aria-labelledby=fm-title-page]")?.scrollIntoView({ block: "start" });
  await until(() => document.querySelectorAll("[role=listitem][data-row]").length > 1, 5000);
}

registerScreen("04A-tex", {
  description: "Document Settings — LaTeX Thesis: Document Parts, Typography, Compiler",
  setup: (ctx) => openLatexThesis(ctx, "04A-tex"),
});

registerScreen("04A-tex-foreign", {
  description: "Document Settings — foreign LaTeX (demo seminar paper): Title page and detected Document Parts",
  setup: openLatexForeign,
});

registerScreen("04A-tex-shell-escape", {
  description: "Document Settings — LaTeX: shell-escape confirmation",
  setup: (ctx) => openLatexThesis(ctx, "04A-tex-shell-escape"),
});

registerScreen("04A", {
  description: "Document Settings: List of figures row highlighted from a click on its page (page outlined), Acknowledgements mid-drag across the main text",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "frontmatter" }),
  setup: async (ctx) => {
    const pid = ctx.mainProject?.id;
    if (!pid) return;
    const session = writeSession(pid);
    const start = performance.now();
    while (!session.compile() && performance.now() - start < 8000) await sleep(16);
    const { requestPartClick } = await import("./FrontMatterView");
    const { requestStaticDrag } = await import("./FrontMatterList");
    requestPartClick("list-of-figures", { hold: true, spread: true });
    // As drawn: lifted 30 px into the main-text row, the gap open at the top of "After the main text".
    requestStaticDrag({
      key: "acknowledgements",
      target: { side: "after", index: 0 },
      // The main-text row has moved up by one row (the origin closed): 30 px below where it shows now.
      dy: ({ row, main }) => main.offsetTop - row.offsetHeight + 30 - row.offsetTop,
    });
  },
});

/** Review aid: edits through the real form (title typed, List of tables on, Declaration moved before the main text). */
registerScreen("04A-edit", {
  description: "Document Settings after editing: new title, List of tables on, Declaration moved before the main text (⌥↑)",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "frontmatter" }),
  setup: async (ctx) => {
    const pid = ctx.mainProject?.id;
    if (!pid) return;
    const session = writeSession(pid);
    const until = async (cond: () => boolean, ms = 8000) => {
      const start = performance.now();
      while (!cond() && performance.now() - start < ms) await sleep(16);
    };
    await until(() => !!session.compile() && !!document.querySelector("[data-field=title] textarea"));
    const rev = session.compile()?.rev ?? 0;
    const title = document.querySelector<HTMLTextAreaElement>("[data-field=title] textarea")!;
    for (const v of ["Adaptive", "Adaptive Retrieval", "Adaptive Retrieval, Revisited"]) {
      title.value = v;
      title.dispatchEvent(new InputEvent("input", { bubbles: true }));
      await sleep(40);
    }
    title.blur();
    document.querySelector<HTMLElement>("[data-row=list-of-tables] [role=switch]")?.click();
    // ⌥↑ until the Declaration crosses the main text.
    for (let i = 0; i < 4 && document.querySelector<HTMLElement>("[data-row=declaration]")?.dataset.side === "after"; i++) {
      document.querySelector<HTMLElement>("[data-row=declaration] [data-grip]")?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowUp", altKey: true, bubbles: true }),
      );
      await sleep(120);
    }
    await sleep(400);
    await until(() => (session.compile()?.rev ?? 0) > rev + 1);
    await sleep(800);
  },
});

registerScreen("04A-typst", {
  description: "Document Settings in Typst mode (template.typ scrolled to config)",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "frontmatter" }),
  setup: async () => {
    const { requestMode } = await import("./FrontMatterView");
    requestMode("typst");
  },
});
