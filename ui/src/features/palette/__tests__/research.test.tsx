import { render, screen } from "@solidjs/testing-library";
import { rememberedSelection } from "~/features/notes/store";
import { takeReaderTarget } from "~/features/reader/api";
import { peekPendingTarget } from "~/features/write/nav";
import type { PaletteItem } from "~/ipc/client";
import { router } from "~/shell/router";
import { CommandPalette, setPaletteSearchForTests } from "../CommandPalette";
import { openTarget, parseTarget } from "../research";

const tick = () => new Promise((r) => setTimeout(r, 0));

const P = "01PROJECT";
const base = { shortcut: null, score: 1 } as const;
const items: PaletteItem[] = [
  {
    ...base,
    id: `paper:${P}/abernathy2020selecting`,
    section: "papers",
    title: "Selecting Evidence before Writing Grounded Answers",
    subtitle: "@abernathy2020selecting · Abernathy et al. 2020 · granularity in 4 highlights",
    icon: "doc",
    matches: [],
    extra: {
      kind: "paper",
      citekey: "abernathy2020selecting",
      text: "Abernathy et al. 2020 · granularity in 4 highlights",
      matches: [24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34],
    },
  },
  {
    ...base,
    id: `highlight:${P}/abernathy2020selecting/h1`,
    section: "highlights",
    title: "treat retrieval at different granularity",
    subtitle: "p. 5 · Abernathy et al. 2020",
    icon: "quote",
    matches: [],
    extra: { kind: "quote", text: "treat retrieval at different granularity", color: "yellow", page: 4, matches: [29, 30, 31] },
  },
  {
    ...base,
    id: `note:${P}/N1`,
    section: "notes",
    title: "Sequence vs. token retrieval",
    subtitle: "edited 2 d ago",
    icon: "notes",
    matches: [],
    extra: { kind: "excerpt", text: "…which granularity works better", matches: [7, 8, 9] },
  },
  {
    ...base,
    id: `manuscript:${P}/chapters/03-retrieval.typ:16`,
    section: "manuscript",
    title: "03-retrieval.typ",
    subtitle: "line 16 · Chapter 3",
    icon: "pen",
    matches: [],
    extra: { kind: "code", text: "[*Model*], [*Granularity*],", matches: [13, 14, 15] },
  },
];

afterEach(() => setPaletteSearchForTests(null));

describe("research targets", () => {
  it("parses item ids", () => {
    expect(parseTarget(`manuscript:${P}/chapters/03-retrieval.typ:16`)).toEqual({
      kind: "manuscript",
      projectId: P,
      path: "chapters/03-retrieval.typ",
      line: 16,
    });
    expect(parseTarget(`highlight:${P}/abernathy2020selecting/h1`)).toEqual({
      kind: "highlight",
      projectId: P,
      citekey: "abernathy2020selecting",
      highlightId: "h1",
    });
    expect(parseTarget("action:project.new")).toBeNull();
  });

  it("opens papers in the reader, notes in Notes, lines in the editor", () => {
    openTarget(items[0]!, { inEditor: false });
    expect(router.current()).toEqual({ kind: "reader", projectId: P, citekey: "abernathy2020selecting", mode: "paper" });

    openTarget(items[1]!, { inEditor: false });
    expect(router.current()).toEqual({ kind: "reader", projectId: P, citekey: "abernathy2020selecting", mode: "paper" });
    expect(takeReaderTarget(P, "abernathy2020selecting")).toEqual({ page: 4, highlightId: "h1" });

    openTarget(items[2]!, { inEditor: false });
    expect(router.current()).toEqual({ kind: "project", projectId: P, view: "notes" });
    expect(rememberedSelection(`07A:${P}`)).toEqual({ projectId: P, id: "N1" });

    openTarget(items[3]!, { inEditor: true });
    expect(router.current()).toMatchObject({ kind: "project", projectId: P, view: "manuscript" });
    expect(peekPendingTarget(P)).toMatchObject({ path: "chapters/03-retrieval.typ", line: 15, flash: true });

    openTarget(items[2]!, { inEditor: true });
    expect(router.current()).toMatchObject({ kind: "project", projectId: P, view: "manuscript" });
  });
});

describe("research rows (00F)", () => {
  it("renders cite key, serif quote, excerpt and code line with bold matches", async () => {
    setPaletteSearchForTests(async (q) => ({ ok: true, data: { query: q, scope: null, items, total: 14 } }));
    render(() => <CommandPalette arg={undefined} close={() => {}} />);
    await tick();
    for (const label of ["Papers", "Highlights", "Notes", "Manuscript"]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
    expect(screen.getByText("@abernathy2020selecting")).toBeInTheDocument();
    const bold = [...document.querySelectorAll("b")].map((b) => b.textContent);
    expect(bold).toEqual(["granularity", "gra", "gra", "Gra"]);
    expect(screen.getByText("p. 5 · Abernathy et al. 2020")).toBeInTheDocument();
    expect(screen.getByText(/· line 16 · Chapter 3/)).toBeInTheDocument();
    // The selected (first) row says "Open ↩".
    expect(screen.getAllByRole("option")[0]).toHaveTextContent("Open ↩");
  });
});
