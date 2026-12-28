/**
 * Deep links for 19B Write — Save as Block (board a3757):
 *   19B         Save as Block, the seeded certificate block with its fields
 *   19B-field   the words "Assistant Teacher" selected → Name the field
 *   19B-exists  the name is already used → Cancel / Replace / Keep Both
 *   19B-cut     a selection in chapter 3 cuts a citation in half → Extend Selection
 *   19B-edit    Edit Block for the seeded "Author bio" block
 *
 * Content comes from the seeded demo blocks (`fixtures/demo/blocks.rs`) and
 * the open document; nothing here is UI copy.
 */
import { call, commands, type Block, type BlockCheck, type BlockMarker } from "~/ipc/client";
import { whenManuscript } from "~/features/write/manuscriptApi";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { now, bootstrap } from "~/shell/stores";
import { openBlockSheet } from "./seams";
import { seedBlockSheet } from "./BlockSheet";

type Seeded = { file: string; block: Block };

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const until = async (cond: () => boolean, timeoutMs: number) => {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(16);
};

import { writeSession } from "~/features/write/session";

const certificateProject = (ctx: ScreenContext) => ctx.projects.find((p) => p.title === "Experience Certificate");

/** The one-page certificate project is the board background for 19B* (not 19B-cut). */
const certRoute = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: certificateProject(ctx)?.id ?? ctx.mainProject?.id ?? "demo",
  view: "manuscript" as const,
});

async function openCertificate(ctx: ScreenContext, select: "paragraph" | "designation" | null) {
  const cert = certificateProject(ctx);
  if (!cert) return;
  const api = await whenManuscript(cert.id);
  if (!api) return;
  const session = writeSession(cert.id);
  api.setPane("preview");
  api.open(session.info()?.main ?? "start.typ");
  api.open("start.typ");
  await until(() => api.openFile() === "start.typ" && api.fileLoaded("start.typ") && !!api.view(), 10000);
  await sleep(100);
  const v = api.view();
  if (!v || !select || v.state.doc.lines < 12) return;
  if (select === "paragraph") {
    const from = v.state.doc.line(9).from;
    const to = v.state.doc.line(12).to;
    v.dispatch({ selection: { anchor: from, head: to }, scrollIntoView: true });
  } else {
    const line = v.state.doc.line(10);
    const at = line.text.indexOf("Assistant Teacher");
    if (at >= 0) {
      v.dispatch({
        selection: { anchor: line.from + at, head: line.from + at + "Assistant Teacher".length },
        scrollIntoView: true,
      });
    }
  }
  await sleep(80);
}

async function seededBlocks(): Promise<Seeded[]> {
  const r = await call(commands.blocksList());
  if (!r.ok) return [];
  return r.data.flatMap((entry) => (entry.kind === "block" ? [{ file: entry.file, block: entry.block }] : []));
}

function checkFor(block: Block, text = block.text, fields = block.fields ?? []): BlockCheck {
  return {
    complete: true,
    range: { from: 0, to: 0 },
    syntax: block.syntax,
    text,
    suggested_name: block.name,
    needs: { citations: [], images: [], labels: [], commands: [] },
    fields,
  };
}

async function markersOf(syntax: Block["syntax"], text: string): Promise<BlockMarker[]> {
  const r = await call(commands.blocksTextMarkers(syntax, text));
  return r.ok ? r.data : [];
}

function idOf(ctx: ScreenContext) {
  return certificateProject(ctx)?.id ?? ctx.mainProject?.id ?? "demo";
}

export function registerBlockSheetScreens() {
  registerScreen("19B", {
    description: "Save as Block: seeded certificate block with fields",
    route: certRoute,
    setup: async (ctx) => {
      await openCertificate(ctx, "paragraph");
      const seeded = await seededBlocks();
      const cert = seeded.find((s) => (s.block.fields?.length ?? 0) > 0) ?? seeded[0];
      if (!cert) return;
      seedBlockSheet(null);
      openBlockSheet({
        mode: "new",
        check: checkFor(cert.block),
        projectId: idOf(ctx),
        file: "start.typ",
        language: cert.block.language,
      });
    },
  });

  registerScreen("19B-field", {
    description: "Save as Block: “Assistant Teacher” selected, Name the field popover",
    route: certRoute,
    setup: async (ctx) => {
      await openCertificate(ctx, "designation");
      const seeded = await seededBlocks();
      const cert = seeded.find((s) => (s.block.fields ?? []).some((f) => !!f.default));
      if (!cert) return;
      const field = (cert.block.fields ?? []).find((f) => !!f.default);
      if (!field?.default) return;
      const markers = await markersOf(cert.block.syntax, cert.block.text);
      const hit = markers.find((m) => m.name === field.name);
      if (!hit) return;
      const from = hit.from;
      const to = from + field.default.length;
      const text = cert.block.text.slice(0, hit.from) + field.default + cert.block.text.slice(hit.to);
      const fields = (cert.block.fields ?? []).filter((f) => f.name !== field.name);
      seedBlockSheet({
        openNewField: { from, to, name: field.name, startOn: true },
        highlight: { from, to },
      });
      openBlockSheet({
        mode: "new",
        check: checkFor(cert.block, text, fields),
        projectId: idOf(ctx),
        file: "start.typ",
        language: cert.block.language,
      });
    },
  });

  registerScreen("19B-exists", {
    description: "Save as Block: name already used → Cancel / Replace / Keep Both",
    route: certRoute,
    setup: async (ctx) => {
      await openCertificate(ctx, "paragraph");
      const seeded = await seededBlocks();
      const cert = seeded.find((s) => (s.block.fields?.length ?? 0) > 0) ?? seeded[0];
      if (!cert) return;
      seedBlockSheet({ nameTaken: true });
      openBlockSheet({
        mode: "new",
        check: checkFor(cert.block),
        projectId: idOf(ctx),
        file: "start.typ",
        language: cert.block.language,
      });
    },
  });

  registerScreen("19B-edit", {
    description: "Edit Block: seeded “Author bio”, editable text",
    route: certRoute,
    setup: async (ctx) => {
      await openCertificate(ctx, null);
      const seeded = await seededBlocks();
      const chosen = seeded.find((s) => s.block.name === "Author bio") ?? seeded[0];
      if (!chosen) return;
      seedBlockSheet(null);
      openBlockSheet({ mode: "edit", block: chosen.block, file: chosen.file });
    },
  });

  registerScreen("19B-cut", {
    description: "Save as Block: selection cuts a citation in half → Extend Selection",
    route: (ctx) => ({
      kind: "project" as const,
      projectId: ctx.mainProject?.id ?? "demo",
      view: "manuscript" as const,
    }),
    setup: async (ctx) => {
      const pid = ctx.mainProject?.id;
      if (!pid) return;
      const api = await whenManuscript(pid);
      if (!api) return;
      const file = "chapters/03-retrieval.typ";
      api.open(file);
      api.markEdited(file, now().getTime());
      await until(() => api.openFile() === file && api.fileLoaded(file) && !!api.view(), 10000);
      await sleep(100);
      const view = api.view();
      if (!view) return;
      const doc = view.state.doc.toString();
      const candidates: Array<[number, number]> = [];
      // A short readable piece of source that cuts a command or bracket.
      const whileAt = doc.indexOf("While Lattice");
      const citeAt = doc.indexOf("@abernathy2020selecting", whileAt >= 0 ? whileAt : 0);
      if (citeAt >= 0) {
        candidates.push([Math.max(0, citeAt - 13), citeAt + 20]);
      }
      const figure = doc.indexOf("#figure(");
      if (figure >= 0) {
        candidates.push([figure, Math.min(doc.length, figure + 38)]);
        candidates.push([figure + 2, figure + 6]);
        candidates.push([figure + 1, figure + 4]);
      }
      const strong = doc.indexOf("*Model*");
      if (strong >= 0) candidates.push([strong + 2, strong + 4]);
      for (const [from, to] of candidates) {
        const r = await call(commands.blocksCheck({ project_id: pid, file, from, to }));
        if (!r.ok || r.data.complete) continue;
        view.dispatch({ selection: { anchor: from, head: to }, scrollIntoView: true });
        view.focus();
        seedBlockSheet(null);
        openBlockSheet({
          mode: "new",
          check: r.data,
          projectId: pid,
          file,
          language: bootstrap()?.profile.writing_language === "german" ? "de" : "en",
          selectedText: doc.slice(from, to),
        });
        return;
      }
    },
  });
}

registerBlockSheetScreens();
