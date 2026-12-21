/**
 * End-to-end test of text highlighting in the real app (issue 3b §B2):
 * `scripts/e2e-reader.sh` runs `--screen 02A-e2e`, which drags over words of
 * a real PDF page with **native** mouse events (`dev_native_drag`: NSEvents
 * through AppKit → WebKit, so `user-select`, hit-testing and the native
 * selection behave exactly as for the user) and checks the whole flow:
 * selection pill → 4 colors, Add note, Quote; Comment tool and ⌥-drag
 * section notes; the same at 200 % zoom. Prints `e2e: PASS|FAIL …` and exits.
 */
import { call, commands, type HighlightColor, type HighlightDto } from "~/ipc/client";
import { setInstantMotion, setReducedMotionOverride } from "~/design/motion";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { activeReader, setReaderTarget, whenMounted } from "./api";
import { layoutMargin } from "./marginLayout";
import { leaderAnchor } from "./geometry";

const PAPER = "abernathy2020selecting";
const PAGE = 3;
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const pid = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";

async function until<T>(fn: () => T | null | undefined | false, ms = 3000): Promise<T | null> {
  const start = performance.now();
  while (performance.now() - start < ms) {
    const v = fn();
    if (v) return v;
    await sleep(25);
  }
  return null;
}

type Line = { spans: HTMLElement[]; text: string };

/** Lines of the page's text layer that are fully visible and not covered by a floating card. */
function visibleLines(page: number): Line[] {
  const spans = [...document.querySelectorAll<HTMLElement>(`[data-page="${page}"] [data-text-layer] > span`)];
  const byTop = new Map<number, HTMLElement[]>();
  for (const s of spans) {
    const t = Math.round(s.getBoundingClientRect().top);
    byTop.set(t, [...(byTop.get(t) ?? []), s]);
  }
  const out: Line[] = [];
  for (const row of [...byTop.entries()].sort((a, b) => a[0] - b[0]).map((e) => e[1])) {
    // The first 4 consecutive words that are on screen and not under a floating card (200 %: line starts are under the paper note).
    const ok = (s: HTMLElement) => {
      if (!/\w{2,}/.test(s.textContent ?? "")) return false;
      const r = s.getBoundingClientRect();
      const y = r.top + r.height / 2;
      return document.elementFromPoint(r.left + 2, y) === s && document.elementFromPoint(r.right - 3, y) === s;
    };
    const sorted = [...row].sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left);
    const i = sorted.findIndex((_, j) => j + 4 <= sorted.length && sorted.slice(j, j + 4).every(ok));
    if (i < 0) continue;
    const run = sorted.slice(i, i + 4);
    out.push({ spans: run, text: run.map((s) => s.textContent!.trim()).join(" ") });
  }
  return out;
}

/** A native drag from the first word's left edge to the last word's right edge. */
/** What the last drag did (failure details). */
let lastDrag = "";

async function dragOver(line: Line, alt = false) {
  const a = line.spans[0]!.getBoundingClientRect();
  const b = line.spans[line.spans.length - 1]!.getBoundingClientRect();
  const y = a.top + a.height / 2;
  const x0 = a.left + 1;
  const x1 = b.right - 2;
  const pts: [number, number][] = [];
  for (let i = 0; i <= 8; i++) pts.push([x0 + ((x1 - x0) * i) / 8, y]);
  // The selection follows the drag events; the button goes up where the last drag ended.
  pts.push([x1, y]);
  const at = document.elementFromPoint(x0 + 1, y);
  lastDrag = `"${line.text}" from (${Math.round(x0)}, ${Math.round(y)}) on <${at?.tagName.toLowerCase()} ${at?.className ?? ""}>`;
  const seen: string[] = [];
  const rec = (e: Event) => seen.push(`${e.type}:${(e.target as Element)?.tagName?.toLowerCase()}${e.defaultPrevented ? "!" : ""}`);
  const types = ["pointerdown", "mousedown", "selectstart", "pointerup"];
  types.forEach((t) => window.addEventListener(t, rec));
  const r = await call(commands.devNativeDrag(pts, alt));
  types.forEach((t) => window.removeEventListener(t, rec));
  lastDrag += `, selected "${window.getSelection()?.toString().slice(0, 30) ?? ""}", events ${seen.join(" ")}, focus <${document.activeElement?.tagName.toLowerCase()}>`;
  if (!r.ok) throw new Error(`native drag failed: ${r.error.message}`);
}

const pill = () => document.querySelector<HTMLElement>('[role="toolbar"][aria-label="Selection"]');
const highlights = () => activeReader?.store.highlights().data ?? [];
/** The saved highlight created since `before` (optimistic `tmp-` rows are replaced by the saved one). */
const newest = (before: Set<string>) => highlights().find((h) => !h.id.startsWith("tmp-") && !before.has(h.id)) ?? null;

registerScreen("02A-e2e", {
  description: "E2E: native drags over real PDF text → highlights in 4 colors, Add note, Quote, Comment tool, ⌥-drag (also at 200 %)",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), PAPER, { page: PAGE });
    await whenMounted("reader");
    const report: string[] = [];
    const created: string[] = [];
    let ok = true;
    const check = (name: string, pass: boolean, detail = "") => {
      if (!pass) detail = `${detail ? `${detail}; ` : ""}last drag: ${lastDrag}`;
      report.push(`${pass ? "ok  " : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
      if (!pass) ok = false;
    };
    try {
      const r = await until(() => activeReader);
      if (!r) throw new Error("reader did not mount");
      const st = r.state;
      st.setTool("highlight");
      await until(() => visibleLines(PAGE).length >= 8, 8000);
      await sleep(400);

      // 4b #4: ⌘/Ctrl + wheel zooms around the pointer (pinch sends the same wheel event).
      {
        const pageEl = document.querySelector<HTMLElement>(`[data-page="${PAGE}"]`);
        const scroller = pageEl?.parentElement?.parentElement;
        if (!scroller) check("Ctrl+wheel zooms around the pointer", false, "no scroller");
        else {
          const before = st.zoom();
          const rect = scroller.getBoundingClientRect();
          const x = rect.left + rect.width / 2;
          const y = rect.top + rect.height / 2;
          scroller.dispatchEvent(
            new WheelEvent("wheel", { deltaY: -120, ctrlKey: true, clientX: x, clientY: y, bubbles: true, cancelable: true }),
          );
          await sleep(120);
          check("Ctrl+wheel zooms around the pointer", st.zoom() > before, `${before} → ${st.zoom()}`);
          st.setZoom(1);
          await sleep(350);
        }
      }

      for (const zoom of [1, 2]) {
        st.setZoom(zoom);
        st.goTo(PAGE, 120);
        await sleep(600);
        const lines = visibleLines(PAGE);
        check(`zoom ${zoom * 100}%: ≥ 8 visible text lines`, lines.length >= 8, `${lines.length}`);
        if (lines.length < 8) continue;
        // Fresh coordinates before every drag (notes and composers may scroll the column).
        const used = new Set<string>();
        const next = (): Line => {
          const l = visibleLines(PAGE).find((x) => !used.has(x.text));
          if (!l) throw new Error("no unused visible text line left");
          used.add(l.text);
          return l;
        };
        const z = `${zoom * 100}%`;

        // Selection pill → each color.
        for (const color of ["yellow", "green", "blue", "pink"] as HighlightColor[]) {
          const line = next();
          const before = new Set(highlights().map((h) => h.id));
          await dragOver(line);
          const p = await until(pill, 2000);
          const sel = window.getSelection()?.toString().trim() ?? "";
          check(`${z} drag selects text`, sel.length > 0, JSON.stringify(sel.slice(0, 40)));
          check(`${z} selection pill shows`, !!p);
          if (!p) continue;
          p.querySelector<HTMLButtonElement>(`button[data-color="${color}"]`)!.click();
          const h = await until(() => newest(before));
          if (h) created.push(h.id);
          check(`${z} ${color} highlight created`, !!h && h.color === color && h.kind === "text", h ? `${h.color} "${h.text}"` : "none");
          check(`${z} ${color} highlight text matches the drag`, !!h && h.text.replace(/\s+/g, " ").includes(line.text.split(" ")[1]!), h?.text);
        }

        // Add note → highlight + its margin card in edit mode.
        {
          const before = new Set(highlights().map((h) => h.id));
          await dragOver(next());
          const p = await until(pill, 2000);
          [...(p?.querySelectorAll("button") ?? [])].find((b) => b.textContent === "Add note")?.click();
          const h = await until(() => newest(before));
          if (h) created.push(h.id);
          check(`${z} Add note creates a highlight and opens its note`, !!h && (await until(() => st.editing() === h.id)) === true);
          st.setEditing(null);
        }

        // Quote → highlight created and handed to the quote action.
        {
          const before = new Set(highlights().map((h) => h.id));
          await dragOver(next());
          const p = await until(pill, 2000);
          const btn = [...(p?.querySelectorAll("button") ?? [])].find((b) => b.textContent?.startsWith("Quote in"));
          btn?.click();
          const h: HighlightDto | null = await until(() => newest(before));
          if (h) created.push(h.id);
          check(`${z} Quote creates a highlight`, !!btn && !!h);
        }

        // Comment tool → section-note draft (bracket + composer).
        {
          st.setTool("comment");
          await dragOver(next());
          const d = await until(() => st.draft());
          check(`${z} Comment tool opens a section-note draft`, !!d && d.text.length > 0 && !pill(), d?.text.slice(0, 40));
          st.setDraft(null);
          st.setTool("highlight");
        }

        // ⌥-drag with the Highlight tool → section-note draft too.
        {
          await dragOver(next(), true);
          const d = await until(() => st.draft());
          check(`${z} ⌥-drag opens a section-note draft`, !!d && d.text.length > 0, d?.text.slice(0, 40) ?? `selection: ${JSON.stringify(window.getSelection()?.toString().slice(0, 40))}, pill: ${!!pill()}`);
          st.setDraft(null);
        }
        window.getSelection()?.removeAllRanges();
      }
    } catch (e) {
      check("no exception", false, String(e));
    }
    for (const id of created) await activeReader?.store.deleteHighlight(id);
    const text = `\n${report.join("\n")}`;
    console.warn(`[e2e] ${ok ? "PASS" : "FAIL"}${text}`);
    await call(commands.devE2eResult(ok, text));
  },
});

/**
 * 4c finding 8: during a pinch (⌘/Ctrl + wheel sends the same zoom path) the
 * margin cards must sit on their highlight's slot in the same frame, not trail
 * the page on a spring. Samples every frame of a zoom-out/zoom-in gesture and
 * compares each card's painted top with the slot the layout resolves for the
 * current geometry.
 */
registerScreen("02A-zoom-e2e", {
  description: "E2E: margin cards stick to the page while pinching (no spring lag during zoom)",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), PAPER, { page: PAGE });
    await whenMounted("reader");
    const report: string[] = [];
    let ok = true;
    const check = (name: string, pass: boolean, detail = "") => {
      report.push(`${pass ? "ok  " : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
      if (!pass) ok = false;
    };
    try {
      const r = await until(() => activeReader);
      if (!r) throw new Error("reader did not mount");
      const st = r.state;
      // Deep links force instant motion (deterministic snapshots); this test is about the
      // spring path, so run the gesture with real springs.
      setInstantMotion(false);
      setReducedMotionOverride(false);
      st.setZoom(1);
      await until(() => document.querySelectorAll("[data-card]").length >= 3, 8000);
      await sleep(500);

      const scroller = document.querySelector<HTMLElement>("[data-reader-body] [data-page]")?.parentElement?.parentElement;
      if (!scroller) throw new Error("no scroller");
      const rect = scroller.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));

      /** Worst distance (px) between a card's painted top and the slot the layout resolves now. */
      const lags = (): { worst: number; detail: string } => {
        const g = st.geometry();
        if (!g) return { worst: 0, detail: "no geometry" };
        const cards = [...document.querySelectorAll<HTMLElement>("[data-card]")];
        const slots = new Map<string, HTMLElement>();
        for (const el of cards) slots.set(el.dataset.card!, el);
        const items = [];
        for (const h of r.store.highlights().data ?? []) {
          if (!slots.has(h.id) || h.not_found) continue;
          const box = g.boxes[h.page];
          const a = leaderAnchor(h.rects);
          if (!a || !box) continue;
          items.push({ id: h.id, y: box.top + a.y * g.k - 20, height: slots.get(h.id)!.offsetHeight });
        }
        const pos = layoutMargin(items, st.editing() ?? st.selected());
        const layer = document.querySelector<HTMLElement>("[data-card]")!.parentElement!;
        const layerTop = layer.getBoundingClientRect().top;
        let worst = 0;
        let detail = `k=${g.k.toFixed(2)} cards=${cards.length} slots=${pos.size}`;
        for (const [id, slot] of pos) {
          const top = slots.get(id)!.getBoundingClientRect().top;
          const d = top - (layerTop + slot);
          if (Math.abs(d) > Math.abs(worst)) {
            worst = d;
            detail = `k=${g.k.toFixed(2)} ${id} ${d.toFixed(1)}px (slot ${slot.toFixed(1)} h ${items.find((i) => i.id === id)?.height})`;
          }
        }
        return { worst: Math.abs(worst), detail };
      };
      const worstLag = () => lags().worst;

      let worst = 0;
      let worstDetail = "";
      let sampled = 0;
      const deltas = [...Array<number>(14).fill(-40), ...Array<number>(18).fill(40)];
      const z0 = st.zoom();
      for (const dy of deltas) {
        scroller.dispatchEvent(
          new WheelEvent("wheel", { deltaY: dy, ctrlKey: true, clientX: x, clientY: y, bubbles: true, cancelable: true }),
        );
        await frame();
        const l = lags();
        if (l.worst > worst) {
          worst = l.worst;
          worstDetail = l.detail;
        }
        sampled++;
      }
      const z1 = st.zoom();
      check(
        "cards stay on their slot while zooming (≤ 1.5 px)",
        worst <= 1.5,
        `worst lag ${worst.toFixed(3)} px over ${sampled} frames, zoom ${z0.toFixed(2)} → ${z1.toFixed(2)}, ${worstDetail}`,
      );
      // And the same after the gesture settles.
      await sleep(400);
      const settledLag = worstLag();
      check("cards stay on their slot after the zoom", settledLag <= 1.5, `lag ${settledLag.toFixed(1)} px`);
    } catch (e) {
      check("no exception", false, String(e));
    }
    const text = `\n${report.join("\n")}`;
    console.warn(`[e2e] ${ok ? "PASS" : "FAIL"}${text}`);
    await call(commands.devE2eResult(ok, text));
  },
});
