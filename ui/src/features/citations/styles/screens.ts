/** Deep links for the citation style sheet: 18A (Typst), 18B (LaTeX), 18C (template). */
import { call, commands, type EngineKind } from "~/ipc/client";
import { router } from "~/shell/router";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { openCitationStyleSheet } from "./request";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function until(cond: () => boolean, ms = 10000) {
  const start = performance.now();
  while (!cond() && performance.now() - start < ms) await sleep(30);
}

async function projectFor(ctx: ScreenContext, templateId: string, title: string, kind: string, fallback: EngineKind) {
  const existing = ctx.projects.find((p) => p.template_id === templateId);
  if (existing) return existing.id;
  const templates = await call(commands.templatesList());
  const template = templates.ok ? templates.data.find((t) => t.id === templateId) : undefined;
  if (!template) return ctx.projects.find((p) => p.engine === fallback)?.id ?? null;
  const created = await call(
    commands.projectsCreate({
      title,
      kind: kind as never,
      engine: template.engine,
      template_id: template.id,
      template_variant: template.variant,
      field: null,
      due: null,
      language: "en",
      location: null,
      github: null,
    }),
  );
  return created.ok ? created.data.id : (ctx.projects.find((p) => p.template_id === templateId)?.id ?? null);
}

async function openDocumentSettings(projectId: string) {
  router.reset({ kind: "project", projectId, view: "frontmatter" });
  await until(() => !!document.querySelector("[data-field=title]"));
}

async function sheetReady(styleId: string) {
  await until(
    () =>
      !!document.querySelector("[role=radiogroup] [role=radio]") &&
      !!document.querySelector(`[data-style-page="${styleId}"]`),
  );
}

registerScreen("18A", {
  description: "Citation style — Picker: APA selected, IEEE pointed, side frames for bad file and own style",
  setup: async (ctx) => {
    const pid = ctx.mainProject?.id;
    if (!pid) return;
    await call(commands.citationsSetStyle(pid, "apa"));
    await openDocumentSettings(pid);
    openCitationStyleSheet({ kind: "document", projectId: pid, previewId: "ieee" });
    await sheetReady("ieee");
  },
});

registerScreen("18B", {
  description: "Citation style — LaTeX: Author and year selected, APA pointed; no Harvard, no add row",
  setup: async (ctx) => {
    const pid = await projectFor(ctx, "latex-thesis", "When to Retrieve: Adaptive Retrieval for Grounded Language Generation", "masters-thesis", "latex");
    if (!pid) return;
    await openDocumentSettings(pid);
    openCitationStyleSheet({ kind: "document", projectId: pid, previewId: "apa" });
    await sheetReady("apa");
  },
});

registerScreen("18C", {
  description: "Citation style — Set by the template: ACL, every row greyed out, Close",
  setup: async (ctx) => {
    const pid = await projectFor(ctx, "acl-paper", "Conference Paper: Adaptive Retrieval", "paper", "latex");
    if (!pid) return;
    router.reset({ kind: "project", projectId: pid, view: "frontmatter" });
    openCitationStyleSheet({ kind: "document", projectId: pid });
    await until(
      () =>
        !!document.querySelector("[data-field=title]") &&
        !!document.querySelector("[role=radiogroup] [role=radio]") &&
        !!document.querySelector('[data-style-page="plainnat"]'),
    );
  },
});
