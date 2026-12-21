/**
 * Recovery deep links (Issue 5 §5): deterministic states for the new artboards.
 *
 *   00L  Projects — crash banner (seeded pending crash report)
 *   03L  Write — repair banner (seeded damaged thesis.toml + .bak, chapter 3 open)
 */
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { whenManuscript } from "~/features/write/manuscriptApi";
import { writeSession } from "~/features/write/session";
import { now } from "~/shell/stores";

const CHAPTER = "chapters/03-retrieval.typ";
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(16);
}

const manuscriptRoute = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: ctx.mainProject?.id ?? "demo",
  view: "manuscript" as const,
});

/** Same editor state as 03A, without the cite popover (03L). */
async function prepare(ctx: ScreenContext) {
  const pid = ctx.mainProject?.id;
  if (!pid) return;
  const api = await whenManuscript(pid);
  if (!api) return;
  api.setPane("preview");
  api.open("main.typ");
  api.open(CHAPTER);
  api.markEdited(CHAPTER, now().getTime());
  await until(() => api.fileLoaded(CHAPTER) && !!api.view(), 8000);
  // Caret after `@asa` on line 24 (03L); the preview follows to chapter 3, page 23.
  const view = api.view();
  if (!view) return;
  const doc = view.state.doc;
  if (doc.lines < 24) return;
  const line = doc.line(24);
  const at = line.text.indexOf("@asa");
  api.reveal({ path: CHAPTER, offset: at >= 0 ? line.from + at + 4 : line.to, center: false });
  await until(() => !!writeSession(pid).compile(), 8000);
}

export function registerRecoveryScreens() {
  registerScreen("00L", {
    description: "Projects home with the crash banner and its seeded report",
    route: { kind: "home", filter: "all" },
  });
  registerScreen("03L", {
    description: "Manuscript with the repair banner for a restored thesis.toml",
    route: manuscriptRoute,
    setup: (ctx) => prepare(ctx),
  });
}
