/**
 * Deep links for the Manuscript artboards (Paper 03A, 03E; Issue 2b chrome):
 *   03A  chapter 3 in the editor (opened after main.typ, so ‹ is enabled),
 *        cursor on line 24 after `@asa` with the grouped cite popover
 *   03E  run with `--scenario compile-error`: cursor in the error range on line 24
 * The preview slice registers 03C (preview window) and 03G; the folder slice 03F.
 */
import { completionProviders, previewNav } from "./seams";
import { writeSession } from "./session";
import { manuscriptApi, whenManuscript, type ManuscriptApi } from "./manuscriptApi";
import { insertBlockIntoView } from "~/features/blocks/insert";
import { toast } from "~/components";
import { t } from "~/i18n";
import { call, commands } from "~/ipc/client";
import { loadCitationContext } from "~/features/research/actions";
import { projectTitle, quoteToastTitle, rememberCopiedQuote, resolveCopiedQuote, shortAuthorYear } from "~/features/research/copiedQuote";
import { citationText, normalizeQuote } from "~/features/research/format";
import { saveQuoteHighlight } from "~/features/research/quotePaste";
import { pasteAsPlainText } from "./intel/paste";
import { openAppMenu } from "~/shell/AppMenu";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { now } from "~/shell/stores";
import { hideWriteStates, showWriteStates } from "./StatesBoard";

const CHAPTER = "chapters/03-retrieval.typ";
const CHAPTER_TEX = "chapters/03-dense-retrieval.tex";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(16);
}

const route = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" as const });

/** The demo seminar paper (LaTeX) of the design world. */
function latexProject(ctx: ScreenContext) {
  return (
    ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report") ??
    ctx.projects.find((p) => p.engine === "latex")
  );
}

/** One-page certificate project (seeded only for 19C / 19A-none). */
function certificateProject(ctx: ScreenContext) {
  return ctx.projects.find((p) => p.title === "Experience Certificate");
}

/** Open a file of a project like the design and wait for the editor + first compile. */
async function prepareProject(api: ManuscriptApi, pid: string, file: string, waitCompile = true): Promise<ManuscriptApi> {
  const session = writeSession(pid);
  api.setPane("preview");
  api.open(session.info()?.main ?? file);
  api.open(file);
  api.markEdited(file, now().getTime());
  await until(() => api.openFile() === file && api.fileLoaded(file) && !!api.view(), 8000);
  await sleep(100);
  if (waitCompile) await until(() => !!session.compile(), 8000);
  return api;
}

/** Open the Add menu from the + button and wait until its DOM is there. */
async function openAddMenuForScreen(api: ManuscriptApi, focusSearch = false) {
  api.openAddMenu(focusSearch);
  await until(() => !!document.querySelector("[data-block-menu]"), 3000);
  await sleep(150);
}

/** Wait for the block list to arrive and focus a row (shows the hover state + "…"). */
async function focusBlockRow(name: string) {
  await until(() => {
    const rows = [...document.querySelectorAll<HTMLElement>("[data-block-row]")];
    return rows.some((r) => r.textContent?.includes(name));
  }, 3000);
  const row = [...document.querySelectorAll<HTMLElement>("[data-block-row]")].find((r) =>
    r.textContent?.includes(name),
  );
  row?.querySelector<HTMLElement>("button")?.focus({ preventScroll: true });
  await sleep(100);
}

const latexRoute = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: latexProject(ctx)?.id ?? "demo",
  view: "manuscript" as const,
});

/** The project a chapter belongs to (Typst thesis vs. LaTeX seminar paper). */
const projectFor = (ctx: ScreenContext, chapter: string) => (chapter.endsWith(".tex") ? latexProject(ctx) : ctx.mainProject);

/** Open the chapter like the design and wait for the editor + first compile. */
async function prepare(ctx: ScreenContext, chapter = CHAPTER, waitCompile = true): Promise<ManuscriptApi | null> {
  const pid = projectFor(ctx, chapter)?.id;
  if (!pid) return null;
  const api = await whenManuscript(pid);
  if (!api) return null;
  api.setPane("preview");
  // History main file → chapter 3: the document bar's ‹ is enabled, › is not (03A).
  api.open(writeSession(pid).info()?.main ?? "main.typ");
  api.open(chapter);
  api.markEdited(chapter, now().getTime());
  const session = writeSession(pid);
  await until(
    () => api.openFile() === chapter && api.fileLoaded(chapter) && !!api.view(),
    8000,
  );
  // One frame so CodeMirror has the chapter document, not the previous view.
  await sleep(100);
  // A LaTeX first build (draft + biber + reruns) takes longer than Typst.
  if (waitCompile) await until(() => !!session.compile(), chapter.endsWith(".tex") ? 60000 : 8000);
  return api;
}

/** Cursor after `@asa` on line 24 (falls back to the end of line 24). */
async function cursorOnLine24(api: ManuscriptApi, opts: { complete: boolean; error: boolean }) {
  const view = api.view();
  if (!view) return;
  const doc = view.state.doc;
  if (doc.lines < 24) return;
  const line = doc.line(24);
  let offset = line.to;
  if (opts.error) {
    const pid = api.projectId;
    const err = writeSession(pid)
      .diagnostics()
      .find((d) => d.severity === "error" && d.path === CHAPTER);
    if (err) offset = Math.min(err.to, doc.length);
  } else {
    const i = line.text.indexOf("@asa");
    if (i >= 0) offset = line.from + i + 4;
  }
  api.reveal({ path: CHAPTER, offset, center: false });
  await sleep(50);
  if (opts.complete && completionProviders().length) {
    // Waits until the popover is actually visible (the engine may be slow on first use).
    const { openCompletionForScreen } = await import("./intel");
    const v = manuscriptApi()?.view();
    if (v) await openCompletionForScreen(v);
  }
}

/** Cursor on `lineNo` (1-based); `beforeEnd` leaves the caret before a trailing period (03A-tex). */
async function cursorOnLatexLine(api: ManuscriptApi, lineNo: number, beforeEnd = true) {
  const view = api.view();
  if (!view || view.state.doc.lines < lineNo) return;
  const line = view.state.doc.line(lineNo);
  const offset = beforeEnd && line.text.endsWith(".") ? line.to - 1 : line.to;
  api.reveal({ path: CHAPTER_TEX, offset, center: false });
  await sleep(50);
}

/** Open the problem list from the status bar diagnostics counter (19D). */
async function openProblemList() {
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('footer[aria-label="Status"] button')];
  const counter = buttons.find((b) => /\b(warnings?|errors?)\b/i.test(b.textContent ?? ""));
  counter?.click();
  await sleep(200);
}

/** Put the cursor on the missing-letter diagnostic so its inline card opens. */
async function revealMissingLetters(api: ManuscriptApi, pid: string, path: string) {
  const d = writeSession(pid)
    .diagnostics()
    .find((x) => x.message.startsWith("Missing letters") && (x.path === path || !!x.path?.endsWith(`/${path}`)));
  if (d) {
    let offset = d.from;
    const view = api.view();
    if (offset === 0 && d.line > 0 && view && d.line <= view.state.doc.lines) {
      offset = view.state.doc.line(d.line).from;
    }
    api.reveal({ path, offset, center: false });
    await sleep(80);
  }
  await until(() => !!document.querySelector(".tw-diag-card"), 4000);
}

/** The 03E demo typo from `fixtures/demo/seed.rs` (compile-error scenario). */
export const DEMO_TYPO = { bad: "corrigan2024sirg", good: "corrigan2024segmentlevel" } as const;

/** 03A-tex / 03M: the chapter with the caret on line 26 (last sentence). */
async function openLatexChapter(ctx: ScreenContext): Promise<ManuscriptApi | null> {
  const api = await prepare(ctx, CHAPTER_TEX);
  if (api) await finishLatexView(api, ctx, 26);
  return api;
}

/** Wait for the build to settle, put the caret on `line`, show page 6 (design). */
async function finishLatexView(api: ManuscriptApi, ctx: ScreenContext, line: number) {
  const pid = latexProject(ctx)?.id;
  if (!pid) return;
  await cursorOnLatexLine(api, line);
  await until(() => writeSession(pid).status() !== "compiling", 15000);
  previewNav.revealPage(5);
  await sleep(800);
  // WebKit keeps the previous glass-pill tile after a status text swap; a
  // display toggle forces a clean repaint before the snapshot.
  const bar = document.querySelector('footer[aria-label="Status"]');
  if (bar instanceof HTMLElement) {
    bar.style.display = "none";
    void bar.offsetHeight;
    bar.style.display = "";
    await sleep(150);
  }
}

/**
 * 03E shows "Showing last successful build": the seeded typo compiles before any
 * good build exists, so fix it once, wait for the page, then re-apply the typo.
 */
async function lastGoodBuild(api: ManuscriptApi, pid: string) {
  const view = api.view();
  if (!view) return;
  const text = view.state.doc.toString();
  const at = text.indexOf(DEMO_TYPO.bad);
  if (at < 0) return;
  view.dispatch({ changes: { from: at, to: at + DEMO_TYPO.bad.length, insert: DEMO_TYPO.good } });
  await until(() => {
    const c = writeSession(pid).compile();
    return !!c?.ok && c.pages.length > 0;
  }, 8000);
  const now = view.state.doc.toString();
  const back = now.indexOf(DEMO_TYPO.good);
  if (back >= 0) {
    view.dispatch({ changes: { from: back, to: back + DEMO_TYPO.good.length, insert: DEMO_TYPO.bad } });
  }
  // The stale build keeps the last good pages, so the 03E preview is never a skeleton.
  await until(() => {
    const c = writeSession(pid).compile();
    return !!c && !c.ok && c.stale && c.pages.length > 0;
  }, 8000);
}

/** 18D: copy a real highlight of the demo paper (printed label p. 6794) and paste it before the TODO. */
async function quotePasted18D(ctx: ScreenContext) {
  const pid = ctx.mainProject?.id;
  const api = await prepare(ctx);
  if (!api || !pid) return;
  const view = api.view();
  if (!view) return;
  const key = "brattle2024input";
  const [hl, detail] = await Promise.all([
    call(commands.highlightsList(pid, key)),
    call(commands.libraryPaper(pid, key)),
  ]);
  if (!hl.ok || !detail.ok) return;
  const h =
    hl.data.find((x) => x.kind !== "area" && x.page === 3 && x.text.includes("Fewer, better-ranked")) ??
    hl.data.find((x) => x.kind !== "area" && x.page === 3) ??
    hl.data.find((x) => x.kind !== "area");
  if (!h) return;
  const p = detail.data;
  const clean = normalizeQuote(h.text);
  const source = await resolveCopiedQuote(
    rememberCopiedQuote({
      projectId: pid,
      citekey: key,
      text: clean,
      clipboard: clean,
      page: h.page,
      lastPage: h.page,
      rects: h.rects,
      section: h.section,
      prefix: "",
      suffix: "",
      color: h.color,
      highlightId: h.id,
      area: false,
      paperTitle: p.row.title,
      paperShort: shortAuthorYear(p.authors, p.row.authors_short, p.row.year),
      sourceProjectTitle: projectTitle(pid),
    }),
  );
  if (!source) return;
  const context = await loadCitationContext(pid, CHAPTER);
  if (!context) return;
  const text = citationText({ context, keys: [key], pages: source.pages, quote: source.text, form: "normal" });
  const doc = view.state.doc;
  const lineNo = Math.min(26, doc.lines);
  const from = doc.line(lineNo).from;
  const beforeRev = writeSession(pid).compile()?.rev ?? 0;
  view.dispatch({
    changes: { from, to: from, insert: `${text}\n\n` },
    selection: { anchor: from + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
  await sleep(120);
  await until(() => {
    const c = writeSession(pid).compile();
    return !!c && c.ok && c.rev > beforeRev;
  }, 12000);
  const saved = await saveQuoteHighlight(pid, source, CHAPTER, text, lineNo);
  toast.show({
    title: quoteToastTitle(source, context),
    meta: saved ? t("research.quote.highlightSaved") : undefined,
    actions: [
      {
        label: t("research.quote.pastePlain"),
        onClick: () => void pasteAsPlainText(source, pid, CHAPTER, from, text),
      },
    ],
  });
  await sleep(300);
}

export function registerWriteScreens() {
  // 09S: the six write/export states on one board (design harness only).
  registerScreen("09S", {
    description: "States — Write & export: export empty, paper empty, engine missing, export failed ×2, empty folder, engine waking",
    route,
    setup: () => {
      hideWriteStates();
      showWriteStates();
    },
  });
  registerScreen("03A", {
    description: "Manuscript: chapter 3, cursor after @asa with the grouped cite popover",
    route,
    setup: async (ctx) => {
      const api = await prepare(ctx);
      if (api) await cursorOnLine24(api, { complete: true, error: false });
    },
  });
  registerScreen("16C", {
    description: "App menu off the Mac with the File submenu open, over the manuscript",
    route,
    setup: async (ctx) => {
      const api = await prepare(ctx);
      if (api) await cursorOnLine24(api, { complete: false, error: false });
      openAppMenu("file");
    },
  });
  // Issue 3: the same state shows "From your Library" above "References" (03I);
  // Issue 11: four key hints on one line, ⇧↩ cites inside the sentence.
  registerScreen("03I", {
    description: "Manuscript: cite from your Library (@asa → library group above References, four key hints)",
    route,
    setup: async (ctx) => {
      const api = await prepare(ctx);
      if (api) await cursorOnLine24(api, { complete: true, error: false });
    },
  });
  registerScreen("18D", {
    description: "Manuscript: quote pasted from the reader with its citation and the 'Paste as plain text' toast",
    route,
    setup: quotePasted18D,
  });
  registerScreen("03E", {
    description: "Manuscript: compile error (run with --scenario compile-error)",
    route,
    setup: async (ctx) => {
      const pid = ctx.mainProject?.id;
      const api = await prepare(ctx);
      if (!api || !pid) return;
      // The typo comes from the demo scenario (`--scenario compile-error`): an unsaved journaled edit.
      await until(() => writeSession(pid).diagnostics().some((d) => d.severity === "error"), 8000);
      await lastGoodBuild(api, pid);
      await cursorOnLine24(api, { complete: false, error: true });
    },
  });
  registerScreen("03A-tex", {
    description: "Manuscript: LaTeX chapter (Dense Retrieval) with stex colours and the PNG preview",
    route: latexRoute,
    setup: async (ctx) => {
      await openLatexChapter(ctx);
    },
  });
  registerScreen("03A-tex-abstract", {
    description: "Manuscript: demo seminar paper, Abstract part opened in main.tex",
    route: latexRoute,
    setup: async (ctx) => {
      const api = await prepare(ctx, "main.tex");
      if (!api) return;
      await until(() => !!document.querySelector("[data-outline-part=abstract]"), 10000);
      document.querySelector<HTMLElement>("[data-outline-part=abstract]")?.click();
      await until(() => api.openFile() === "main.tex", 8000);
      await sleep(400);
    },
  });
  registerScreen("03A-tex-chapter", {
    description: "Manuscript: demo seminar paper, Conclusion clicked in the outline (sync bar on its heading only)",
    route: latexRoute,
    setup: async (ctx) => {
      const api = await prepare(ctx, "main.tex");
      if (!api) return;
      const row = () => document.querySelector<HTMLElement>('[data-outline-row="5"]');
      await until(() => !!row(), 10000);
      row()?.click();
      await until(() => api.openFile() === "chapters/05-conclusion.tex", 8000);
      // The caret on the heading line, as after a real click into the editor.
      api.reveal({ path: "chapters/05-conclusion.tex", offset: 10, center: false });
      await sleep(1500);
    },
  });
  registerScreen("03E-tex", {
    description: "Manuscript: LaTeX compile error (run with --scenario compile-error-tex)",
    route: latexRoute,
    setup: async (ctx) => {
      const pid = latexProject(ctx)?.id;
      const api = await prepare(ctx, CHAPTER_TEX);
      if (!api || !pid) return;
      await cursorOnLatexLine(api, 20, false);
      await until(() => writeSession(pid).diagnostics().some((d) => d.severity === "error"), 20000);
      await until(() => writeSession(pid).status() !== "compiling", 15000);
      previewNav.revealPage(5);
      await sleep(200);
    },
  });
  // 03M: the scenario journals `algorithm2e` into main.tex + chapter 3; the
  // missing package stays "Installing…" (host InstallMode::Pending).
  registerScreen("03M", {
    description: "Manuscript: installing algorithm2e (run with --scenario install-package-tex)",
    route: latexRoute,
    setup: async (ctx) => {
      const pid = latexProject(ctx)?.id;
      const api = await prepare(ctx, CHAPTER_TEX);
      if (!api || !pid) return;
      await until(() => writeSession(pid).packages().length > 0, 20000);
      await finishLatexView(api, ctx, 26);
    },
  });
  registerScreen("03M-offline", {
    description: "Manuscript: package needed offline (run with --scenario offline-package-tex)",
    route: latexRoute,
    setup: async (ctx) => {
      const pid = latexProject(ctx)?.id;
      const api = await prepare(ctx, CHAPTER_TEX);
      if (!api || !pid) return;
      await until(
        () => writeSession(pid).diagnostics().some((d) => d.message.includes("algorithm2e")),
        20000,
      );
      await finishLatexView(api, ctx, 26);
    },
  });
  registerScreen("03A-select", {
    description: "Manuscript: part of the current line selected (selection stays visible on the active line)",
    route,
    setup: async (ctx) => {
      const api = await prepare(ctx);
      const v = api?.view();
      if (!v || v.state.doc.lines < 24) return;
      const line = v.state.doc.line(24);
      v.focus();
      v.dispatch({ selection: { anchor: line.from + 4, head: line.from + 30 }, scrollIntoView: true });
      await sleep(100);
    },
  });
  // Issue 12 unfilled: the certificate with one typed name (王小明) and one
  // empty field (Service period): both warnings, problem list open (19D).
  registerScreen("19D", {
    description: "Manuscript: empty field and missing letters, problem list open",
    route: (ctx) => ({
      kind: "project",
      projectId: ctx.projects.find((p) => p.title === "Experience Certificate")?.id ?? "demo",
      view: "manuscript",
    }),
    setup: async (ctx) => {
      const pid = ctx.projects.find((p) => p.title === "Experience Certificate")?.id;
      if (!pid) return;
      const api = await whenManuscript(pid);
      if (!api) return;
      const session = writeSession(pid);
      api.setPane("preview");
      api.open(session.info()?.main ?? "start.typ");
      api.open("start.typ");
      await until(() => api.openFile() === "start.typ" && api.fileLoaded("start.typ") && !!api.view(), 8000);
      await sleep(100);
      await until(() => !!session.compile(), 8000);
      const view = api.view();
      if (!view) return;
      const text = view.state.doc.toString();
      const name = text.indexOf("⟦Name⟧");
      if (name >= 0) view.dispatch({ changes: { from: name, to: name + "⟦Name⟧".length, insert: "王小明" } });
      const line9 = view.state.doc.line(9);
      api.reveal({ path: "start.typ", offset: Math.min(line9.from + 28, line9.to), center: false });
      await until(() => {
        const ds = writeSession(pid).diagnostics();
        return (
          ds.some((d) => d.message.startsWith("Missing letters")) &&
          ds.some((d) => d.title === "Fill in: Service period") &&
          !ds.some((d) => d.title === "Fill in: Name")
        );
      }, 15000);
      await sleep(150);
      await openProblemList();
    },
  });
  // Issue 12 letters: missing letters in a Typst project (run with --scenario missing-letters).
  registerScreen("19D-letters", {
    description: "Manuscript: letters without a font, inline card and problem list (run with --scenario missing-letters)",
    route,
    setup: async (ctx) => {
      const pid = ctx.mainProject?.id;
      const api = await prepare(ctx, CHAPTER);
      if (!api || !pid) return;
      await until(
        () => writeSession(pid).diagnostics().some((d) => d.message.startsWith("Missing letters") && d.path === CHAPTER),
        15000,
      );
      await revealMissingLetters(api, pid, CHAPTER);
      await openProblemList();
    },
  });
  // Issue 12 letters: pdfLaTeX project with a letter it cannot print.
  registerScreen("19D-tex", {
    description: "Manuscript: missing letters in a pdfLaTeX project (run with --scenario missing-letters)",
    route: latexRoute,
    setup: async (ctx) => {
      const pid = latexProject(ctx)?.id;
      const api = await prepare(ctx, CHAPTER_TEX);
      if (!api || !pid) return;
      await until(() => writeSession(pid).diagnostics().some((d) => d.message.startsWith("Missing letters")), 60000);
      await until(() => writeSession(pid).status() !== "compiling", 30000);
      await revealMissingLetters(api, pid, CHAPTER_TEX);
      await openProblemList();
    },
  });

  // ── Issue 12: block menu and filling in a block (19A, 19C) ────────────────
  const openBlocks = async (ctx: ScreenContext) => {
    const api = await prepare(ctx);
    if (!api) return null;
    const v = api.view();
    if (v && v.state.doc.lines >= 25) {
      api.reveal({ path: CHAPTER, offset: v.state.doc.line(25).from, center: false });
      await sleep(80);
    }
    await openAddMenuForScreen(api);
    return api;
  };

  registerScreen("19A", {
    description: "Manuscript: one + button opens the Add menu with the blocks (Experience certificate hovered)",
    route,
    setup: async (ctx) => {
      const api = await openBlocks(ctx);
      if (api) await focusBlockRow("Experience certificate");
    },
  });
  registerScreen("19A-empty", {
    description: "Manuscript: Add menu with no blocks yet (explains blocks with one example)",
    route,
    setup: async (ctx) => {
      const api = await openBlocks(ctx);
      if (!api) return;
      await until(() => !!document.querySelector("[data-block-menu]")?.textContent?.includes("Write it once"), 3000);
      await sleep(100);
    },
  });
  registerScreen("19A-none", {
    description: "Manuscript: blank Typst document, no file open — New Section, figure and blocks greyed",
    route: (ctx) => ({
      kind: "project" as const,
      projectId: certificateProject(ctx)?.id ?? ctx.mainProject?.id ?? "demo",
      view: "manuscript" as const,
    }),
    setup: async (ctx) => {
      const cert = certificateProject(ctx);
      if (!cert) return;
      const api = await whenManuscript(cert.id);
      if (!api) return;
      await prepareProject(api, cert.id, "start.typ", true);
      api.closeFile();
      await until(() => api.openFile() === null, 3000);
      await sleep(100);
      await openAddMenuForScreen(api);
      await until(() => !!document.querySelector("[data-block-row]"), 3000);
      await sleep(150);
    },
  });
  registerScreen("19A-damaged", {
    description: "Manuscript: Add menu with a damaged block file and one made with a newer version",
    route,
    setup: async (ctx) => {
      const api = await openBlocks(ctx);
      if (!api) return;
      await until(() => !!document.querySelector("[data-block-menu]")?.textContent?.includes("cover-letter-opening"), 3000);
      await sleep(100);
    },
  });
  registerScreen("19A-latex", {
    description: "Manuscript: Add menu in a Typst project with three LaTeX blocks not shown",
    route,
    setup: async (ctx) => {
      const api = await openBlocks(ctx);
      if (!api) return;
      await until(
        () => !!document.querySelector("[data-block-menu]")?.textContent?.includes("LaTeX blocks are not shown"),
        3000,
      );
      await sleep(100);
    },
  });
  registerScreen("19C", {
    description: "Manuscript: a certificate block was just inserted into a blank Typst page; Name field selected",
    route: (ctx) => ({
      kind: "project" as const,
      projectId: certificateProject(ctx)?.id ?? ctx.mainProject?.id ?? "demo",
      view: "manuscript" as const,
    }),
    setup: async (ctx) => {
      const cert = certificateProject(ctx);
      if (!cert) return;
      const api = await whenManuscript(cert.id);
      if (!api) return;
      await prepareProject(api, cert.id, "start.typ", true);
      const v = api.view();
      if (!v || v.state.doc.lines < 7) return;
      const beforeRev = writeSession(cert.id).compile()?.rev ?? 0;
      v.focus();
      v.dispatch({ selection: { anchor: v.state.doc.line(9).from }, scrollIntoView: true });
      await sleep(80);
      const listed = await call(commands.blocksList());
      const entry = listed.ok
        ? listed.data.find((e) => e.kind === "block" && e.block.name === "Experience certificate")
        : undefined;
      if (!entry || entry.kind !== "block") return;
      const res = await insertBlockIntoView(v, cert.id, "start.typ", entry.block.id);
      if (!res.ok) {
        console.error("[19C] insert block:", res.message);
        return;
      }
      await sleep(500);
      await until(() => {
        const s = writeSession(cert.id);
        const c = s.compile();
        return s.status() !== "compiling" && (c?.rev ?? 0) > beforeRev && !!c?.ok;
      }, 10000);
      await sleep(400);
    },
  });
}
