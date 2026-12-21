import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { createSignal, For } from "solid-js";
import { setReducedMotionOverride, tapMotion, type Transition } from "~/design/motion";
import type { DocumentInfoDto, FrontMatterUpdate } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setWriteSessionForTests } from "~/features/write/session";
import { setEditorNav } from "~/features/write/seams";
import type { PreviewPaneProps } from "~/features/preview/api";
import { FrontMatterScreen, PART_HIGHLIGHT_MS } from "../FrontMatterView";
import { demoInfo, munsterForm } from "./fixtures";

// The preview is the preview slice's component: stand in with buttons that click points on pages.
const HITS = {
  supervisor: { page: 0, x_pt: 350, y_pt: 645 },
  firstAssessor: { page: 0, x_pt: 350, y_pt: 665 },
  listOfFigures: { page: 4, x_pt: 300, y_pt: 400 },
  declarationAuthor: { page: 55, x_pt: 100, y_pt: 505 },
  mainText: { page: 20, x_pt: 300, y_pt: 400 },
  titleBlank: { page: 0, x_pt: 20, y_pt: 20 },
};
let lastProps: PreviewPaneProps | undefined;
vi.mock("~/features/preview", () => ({
  PreviewPane: (p: PreviewPaneProps) => {
    lastProps = p;
    return (
      <div>
        {p.header}
        <For each={Object.entries(HITS)}>
          {([name, hit]) => (
            <button type="button" data-testid={`hit-${name}`} onClick={() => p.onPageClick?.(hit)}>
              {name}
            </button>
          )}
        </For>
        <ul data-testid="overlays">
          <For each={p.overlays?.() ?? []}>
            {(o) => (
              <li>
                {o.kind ?? "field"}:{o.page}:{Math.round(o.y_pt)}:{o.label}
              </li>
            )}
          </For>
        </ul>
      </div>
    );
  },
}));
vi.mock("~/features/write/TypstEditor", () => ({
  TypstEditor: (p: { path: string }) => <div data-testid="typst-editor">{p.path}</div>,
}));

const PID = "p1";

function session() {
  const [compile] = createSignal({
    project_id: PID,
    rev: 1,
    ok: true,
    duration_ms: 10,
    pages: Array.from({ length: 56 }, (_, i) => ({ hash: String(i).padStart(32, "0"), width_pt: 595, height_pt: 842 })),
    diagnostics: [],
    errors: 0,
    warnings: 0,
    stale: false,
    built_at: null,
  });
  setWriteSessionForTests(PID, {
    projectId: PID,
    info: () => undefined,
    error: () => null,
    compile,
    status: () => "idle",
    packages: () => [],
    diagnostics: () => [],
    reload: async () => {},
  });
}

const overlayTexts = () => [...screen.getByTestId("overlays").querySelectorAll("li")].map((li) => li.textContent);
const row = (key: string) => document.querySelector<HTMLElement>(`[data-row=${key}]`)!;
const rowKeys = () => [...document.querySelectorAll<HTMLElement>("[role=listitem][data-row]")].map((e) => e.dataset.row);

describe("04A Document Settings", () => {
  let fmWrites: FrontMatterUpdate[][];
  let form = munsterForm();
  let info: DocumentInfoDto = demoInfo();
  let fail = false;
  const calls: string[] = [];
  const nav = vi.fn();
  beforeEach(() => {
    fmWrites = [];
    calls.length = 0;
    fail = false;
    form = munsterForm();
    info = demoInfo();
    nav.mockReset();
    setEditorNav({ open: nav });
    session();
    mockCommands({
      frontmatter_get: () => form,
      frontmatter_set_front_matter: (a) => {
        fmWrites.push(a.rows as FrontMatterUpdate[]);
        if (fail) throw { kind: "io", message: "disk full" };
        form = { ...form, rev: form.rev + 1 };
        return form;
      },
      engine_document_info: () => {
        calls.push("document_info");
        return info;
      },
      engine_jump_from_cursor: () => {
        calls.push("jump_from_cursor");
        return [{ page: 0, x_pt: 100, top_pt: 200, bottom_pt: 240, cursor_x_pt: 100, cursor_y_pt: 210 }];
      },
      engine_jump_from_click: (a) => {
        calls.push(`jump_from_click:${a.page}`);
        return { kind: "source", path: "template.typ", offset: 390, line: 1, col: 1 };
      },
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    clearMocks();
    setEditorNav(null);
    setWriteSessionForTests(PID, null);
    setReducedMotionOverride(null);
    tapMotion(null);
  });

  it("is called Document Settings and shows Document Parts with the main text in the middle", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    expect(await screen.findByDisplayValue(/^When to Retrieve/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Document Settings" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Document parts" })).toBeInTheDocument();
    expect(screen.getByText("Before the main text")).toBeInTheDocument();
    expect(screen.getByText("After the main text")).toBeInTheDocument();
    expect(rowKeys()).toEqual([
      "abstract",
      "toc",
      "list-of-figures",
      "list-of-tables",
      "acknowledgements",
      "main-text",
      "bibliography",
      "appendix",
      "declaration",
    ]);
    const main = row("main-text");
    expect(main).toHaveTextContent("Main text · 6 chapters");
    await waitFor(() => expect(main).toHaveTextContent("pp. 1–47"));
    // The main text has no handle and no toggle; fixed parts have no handle.
    expect(main.querySelector("[data-grip], [role=switch]")).toBeNull();
    expect(row("bibliography").querySelector("[data-grip]")).toBeNull();
    expect(screen.getAllByRole("button", { name: /^Move / })).toHaveLength(5);
    expect(screen.getByText("Click a field or a page to find it in the settings")).toBeInTheDocument();
  });

  it("⌥↓ moves a part across the main text and writes the new order with sides", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    const grip = await screen.findByRole("button", { name: /^Move Acknowledgements/ });
    fireEvent.keyDown(grip, { key: "ArrowDown", altKey: true });
    expect(row("acknowledgements").dataset.side).toBe("after");
    expect(rowKeys().slice(4, 7)).toEqual(["main-text", "bibliography", "acknowledgements"]);
    await waitFor(() => expect(fmWrites).toHaveLength(1));
    const w = fmWrites[0]!;
    expect(w.map((r) => `${r.key}:${r.side}`)).toEqual([
      "abstract:before",
      "toc:before",
      "list-of-figures:before",
      "list-of-tables:before",
      "bibliography:after",
      "acknowledgements:after",
      "appendix:after",
      "declaration:after",
    ]);
  });

  describe("pointer drag", () => {
    // jsdom has no layout: stack the list's blocks (rows 40, eyebrows 28/46, main text 8 + 44).
    const height = (el: HTMLElement) =>
      el.dataset.row === "main-text" ? 44 : el.getAttribute("role") === "presentation" ? (el.textContent?.startsWith("After") ? 46 : 28) : 40;
    const top = (el: HTMLElement) => {
      let y = el.dataset.row === "main-text" ? 8 : 0;
      for (let p = el.previousElementSibling as HTMLElement | null; p; p = p.previousElementSibling as HTMLElement | null)
        y += height(p) + (p.dataset.row === "main-text" ? 8 : 0);
      return y;
    };
    beforeEach(() => {
      vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
        return height(this);
      });
      vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
        return top(this);
      });
    });
    afterEach(() => vi.restoreAllMocks());

    // jsdom has no PointerEvent: a MouseEvent carries clientY, pointerId is added.
    const pointer = (el: HTMLElement, type: string, clientY: number) => {
      const e = new MouseEvent(type, { bubbles: true, button: 0, clientY });
      Object.defineProperty(e, "pointerId", { value: 1 });
      el.dispatchEvent(e);
    };
    const drag = async (key: string, dy: number) => {
      const el = row(key);
      pointer(el, "pointerdown", 100);
      for (let i = 1; i <= 10; i++) {
        pointer(el, "pointermove", 100 + (dy * i) / 10);
        await new Promise((r) => setTimeout(r, 30));
      }
      await new Promise((r) => setTimeout(r, 120)); // settle: no release velocity
      pointer(el, "pointerup", 100 + dy);
    };

    it("dragging Acknowledgements past the main text drops it after it", async () => {
      render(() => <FrontMatterScreen projectId={PID} />);
      await screen.findByDisplayValue(/^When to Retrieve/);
      await drag("acknowledgements", 140);
      expect(row("acknowledgements").dataset.side).toBe("after");
      await waitFor(() => expect(fmWrites).toHaveLength(1));
      expect(fmWrites[0]!.find((r) => r.key === "acknowledgements")!.side).toBe("after");
      expect(fmWrites[0]!.map((r) => r.key).slice(4, 7)).toEqual(["bibliography", "acknowledgements", "appendix"]);
    });

    it("a part the template keeps after the main text rubber-bands at it", async () => {
      render(() => <FrontMatterScreen projectId={PID} />);
      await screen.findByDisplayValue(/^When to Retrieve/);
      await drag("appendix", -200);
      expect(row("appendix").dataset.side).toBe("after");
      expect(fmWrites).toHaveLength(0);
    });
  });

  it("⌥↑ on a part the template keeps after the main text stops at the boundary", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    const grip = await screen.findByRole("button", { name: /^Move Appendix/ });
    fireEvent.keyDown(grip, { key: "ArrowUp", altKey: true });
    expect(row("appendix").dataset.side).toBe("after");
    expect(fmWrites).toHaveLength(0);
  });

  it("rolls a failed move back", async () => {
    fail = true;
    render(() => <FrontMatterScreen projectId={PID} />);
    const grip = await screen.findByRole("button", { name: /^Move Declaration/ });
    fireEvent.keyDown(grip, { key: "ArrowUp", altKey: true });
    fireEvent.keyDown(grip, { key: "ArrowUp", altKey: true });
    await waitFor(() => expect(fmWrites.length).toBeGreaterThan(0));
    await waitFor(() => expect(row("declaration").dataset.side).toBe("after"));
  });

  it("toggling List of tables writes the full order with the new flag", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    const toggle = await screen.findByRole("switch", { name: "List of tables" });
    fireEvent.click(toggle);
    await waitFor(() => expect(fmWrites).toHaveLength(1));
    expect(fmWrites[0]!.map((r) => r.key)).toEqual(form.front_matter.map((r) => r.key));
    expect(fmWrites[0]!.find((r) => r.key === "list-of-tables")!.enabled).toBe(true);
  });

  it("focusing fields with identical values outlines their own places (markers, no source lookup)", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    const [sup, first] = await screen.findAllByDisplayValue("Prof. Dr. Anna Weber");
    fireEvent.focus(sup!);
    await waitFor(() => expect(overlayTexts()).toEqual(["field:0:634:Supervisor"]));
    fireEvent.focus(first!);
    await waitFor(() => expect(overlayTexts()).toEqual(["field:0:654:First assessor"]));
    // A field shown twice (title page + declaration) is outlined twice.
    fireEvent.focus(screen.getByDisplayValue("Lena Hoffmann"));
    await waitFor(() => expect(overlayTexts()).toEqual(["field:0:354:Author", "field:55:494:Author"]));
    expect(calls).not.toContain("jump_from_cursor");
    // Markers are fetched once per compile rev.
    expect(calls.filter((c) => c === "document_info")).toHaveLength(1);
  });

  it("falls back to the source position for a field without markers", async () => {
    info = demoInfo({ markers: demoInfo().markers.filter((m) => m.key !== "title") });
    render(() => <FrontMatterScreen projectId={PID} />);
    fireEvent.focus(await screen.findByDisplayValue(/^When to Retrieve/));
    await waitFor(() => expect(overlayTexts()).toEqual(["field:0:194:Title"]));
    expect(calls).toContain("jump_from_cursor");
  });

  it("clicking a field's place on the page focuses that field", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    const [sup, first] = await screen.findAllByDisplayValue("Prof. Dr. Anna Weber");
    fireEvent.click(screen.getByTestId("hit-firstAssessor"));
    await waitFor(() => expect(document.activeElement).toBe(first));
    fireEvent.click(screen.getByTestId("hit-supervisor"));
    await waitFor(() => expect(document.activeElement).toBe(sup));
    fireEvent.click(screen.getByTestId("hit-declarationAuthor"));
    await waitFor(() => expect(document.activeElement).toBe(screen.getByDisplayValue("Lena Hoffmann")));
    expect(calls.filter((c) => c.startsWith("jump_from_click"))).toEqual([]);
  });

  it("clicking a part's page highlights its row and outlines the page without toggling it", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    const toggle = screen.getByRole("switch", { name: "List of figures" });
    const checked = toggle.getAttribute("aria-checked");
    vi.useFakeTimers({ shouldAdvanceTime: true });
    fireEvent.click(screen.getByTestId("hit-listOfFigures"));
    await waitFor(() => expect(row("list-of-figures").className).toMatch(/highlight/));
    expect(overlayTexts()).toEqual(["page:4:0:List of figures"]);
    expect(toggle.getAttribute("aria-checked")).toBe(checked);
    expect(fmWrites).toHaveLength(0);
    vi.advanceTimersByTime(PART_HIGHLIGHT_MS + 10);
    await waitFor(() => expect(row("list-of-figures").className).not.toMatch(/highlight/));
    expect(overlayTexts()).toEqual([]);
  });

  it("a page shared by two parts names and highlights both", async () => {
    // Acknowledgements written on the list of figures' page.
    info = demoInfo({ markers: demoInfo().markers.map((m) => (m.key === "acknowledgements" ? { ...m, page: 4 } : m)) });
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByTestId("hit-listOfFigures"));
    await waitFor(() => expect(row("list-of-figures").className).toMatch(/highlight/));
    expect(row("acknowledgements").className).toMatch(/highlight/);
    expect(row("abstract").className).not.toMatch(/highlight/);
    expect(overlayTexts()).toEqual(["page:4:0:List of figures · Acknowledgements"]);
  });

  it("never opens the source from the preview; clicks elsewhere do nothing", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    expect(lastProps?.onJump).toBeUndefined();
    expect(lastProps?.onPageClick).toBeTypeOf("function");
    const focused = document.activeElement;
    fireEvent.click(screen.getByTestId("hit-mainText"));
    fireEvent.click(screen.getByTestId("hit-titleBlank"));
    await new Promise((r) => setTimeout(r, 20));
    expect(document.activeElement).toBe(focused);
    expect(document.querySelector("[class*=highlight]")).toBeNull();
    expect(nav).not.toHaveBeenCalled();
    expect(calls.filter((c) => c.startsWith("jump_from_click"))).toEqual([]);
  });

  it("templates without markers map clicks through the source range (still no navigation)", async () => {
    info = demoInfo({ markers: [] });
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByTestId("hit-titleBlank"));
    await waitFor(() => expect(document.activeElement).toBe(screen.getByDisplayValue("Lena Hoffmann")));
    expect(nav).not.toHaveBeenCalled();
  });

  it("a parse error freezes the form and explains why", async () => {
    form = munsterForm({ parse_error: { message: "unclosed delimiter", line: 12 } });
    render(() => <FrontMatterScreen projectId={PID} />);
    expect(await screen.findByText(/template.typ doesn’t parse \(line 12\)/)).toBeInTheDocument();
    expect(screen.getByDisplayValue(/^When to Retrieve/)).toBeDisabled();
    expect(screen.getByRole("switch", { name: "List of tables" })).toBeDisabled();
  });

  it("Typst mode shows template.typ in the editor", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByRole("radio", { name: "Typst" }));
    expect(await screen.findByTestId("typst-editor")).toHaveTextContent("template.typ");
  });

  it("Form ⇄ Typst cross-fades on fade.base (C9)", async () => {
    const seen: Array<{ opacity?: unknown; transition?: Transition }> = [];
    tapMotion((_el, to, transition) => seen.push({ opacity: (to as Record<string, unknown>).opacity, transition }));
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByRole("radio", { name: "Typst" }));
    await screen.findByTestId("typst-editor");
    const out = seen.find((s) => s.opacity === 0);
    expect(out).toBeDefined();
    expect(out!.transition).toMatchObject({ duration: 0.2 });
  });
});
