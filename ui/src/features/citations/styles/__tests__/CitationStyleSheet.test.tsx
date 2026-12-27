import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FrontMatterForm, ProjectSummary, StyleChange, StyleUndo } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setProjectsForTests } from "~/shell/stores";
import { setEditorNav } from "~/features/write/seams";
import { toast } from "~/components";
import { resetStyleTableForTests } from "../table";
import { closeCitationStyleSheet, openCitationStyleSheet } from "../request";
import { CitationStyleSheetHost } from "../CitationStyleSheet";
import { STYLES } from "./fixtures";

const dialog = { open: vi.fn() };
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: (...args: unknown[]) => dialog.open(...args) }));

const project = (engine: "typst" | "latex" = "typst", over: Partial<ProjectSummary> = {}) =>
  ({
    id: "p1",
    path: "/tmp/p1",
    title: "Master's Thesis",
    short_title: "Retrieval",
    kind: "masters-thesis",
    status: "active",
    engine,
    engine_version: "1",
    template_id: engine === "latex" ? "latex-thesis" : "uni-ms-thesis",
    template_variant: "master",
    language: "en",
    field: "Informatics",
    due: null,
    last_opened: null,
    last_edited: null,
    word_count: null,
    page_count: null,
    chapter_progress: [],
    current_chapter: null,
    thumbnail_url: null,
    missing: false,
    archived: false,
    read_only: false,
    ...over,
  }) as ProjectSummary;

const form = (style: string): FrontMatterForm =>
  ({
    template: { id: "uni-ms-thesis", name: "Uni Münster", version: "0.1.0", variant: "master", unofficial: true, disclaimer: "", update_available: null },
    fields: [],
    front_matter: [],
    chapter_count: 1,
    typography: { body_font: "Libertinus Serif", body_size: 11, citation_style: style, font_options: [], size_options: [], citation_styles: [], set_by_template: false },
    parse_error: null,
    path: "template.typ",
    rev: 1,
    ...({} as object),
  }) as FrontMatterForm;

function pickerFor(
  engine: "typst" | "latex",
  current: string,
  over: { locked?: boolean; extra?: { id: string; name: string; kind: "author-date" }; own?: { id: string; name: string; path: string }[] } = {},
) {
  const rows = STYLES.filter((s) => (engine === "latex" ? s.biblatex != null : s.typst_name != null))
    .map((s) => ({
      id: s.id,
      name: s.name,
      kind: s.kind,
      current: s.id === current,
      set_by_template: !!over.locked,
    }));
  if (over.extra) rows.unshift({ ...over.extra, current: true, set_by_template: !!over.locked });
  return {
    styles: rows,
    own_files: over.own ?? [],
    current,
    set_by_template: !!over.locked,
  };
}

function baseMocks(
  over: Record<string, (a: Record<string, unknown>) => unknown> = {},
  current = "apa",
  engine: "typst" | "latex" = "typst",
  locked = false,
) {
  mockCommands({
    citations_styles: () => STYLES,
    citations_picker: () => pickerFor(engine, current, { locked }),
    frontmatter_get: () => form(current),
    citations_hint: () => "ieee",
    ...over,
  });
}

const change = (over: Partial<StyleChange> = {}): StyleChange => ({
  old_style: "apa",
  new_style: "ieee",
  adjusted: 14,
  unrecognised: [],
  undo_token: "tok",
  ...over,
});

const undo = (over: Partial<StyleUndo> = {}): StyleUndo => ({ restored: 14, failed: [], ...over });

const mountHost = () => {
  render(() => <CitationStyleSheetHost />);
};

const activeToasts = () => toast.list().filter((x) => !x.leaving);
const lastToast = () => activeToasts().at(-1)!;
const clickToastAction = (label: string) => {
  const action = lastToast().actions?.find((a) => a.label === label);
  expect(action, `toast action ${label}`).toBeTruthy();
  action!.onClick();
};

afterEach(() => {
  clearMocks();
  closeCitationStyleSheet();
  resetStyleTableForTests();
  toast.list().forEach((x) => toast.dismiss(x.id));
  setProjectsForTests([], null);
  setEditorNav(null);
  dialog.open.mockReset();
});

describe("CitationStyleSheet over Document Settings", () => {
  it("shows the change line, applies with citations_set_style, and Undo restores with its own result", async () => {
    setProjectsForTests([project()], null);
    const calls: { projectId: string; style: string }[] = [];
    let undoToken = "";
    baseMocks({
      citations_set_style: (a) => {
        calls.push({ projectId: a.projectId as string, style: a.style as string });
        undoToken = "tok-1";
        return change({ undo_token: "tok-1" });
      },
      citations_undo_style: (a) => {
        expect(a.token).toBe(undoToken);
        return undo();
      },
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    const ieee = await screen.findByRole("radio", { name: /^IEEE\./ });
    fireEvent.pointerEnter(ieee);
    expect(screen.getByText("If you choose IEEE: names become numbers. The list is sorted by first use.")).toBeInTheDocument();
    expect(screen.getByText("Your page numbers stay as they are. You can undo it.")).toBeInTheDocument();
    fireEvent.click(ieee);
    await waitFor(() => expect(lastToast()?.title).toBe("Style is now IEEE"));
    expect(calls).toEqual([{ projectId: "p1", style: "ieee" }]);
    expect(lastToast().meta).toBe("14 page numbers adjusted");
    clickToastAction("Undo");
    await waitFor(() => expect(lastToast()?.title).toBe("Style is back to APA"));
    expect(lastToast().meta).toBe("14 page numbers restored");
  });

  it("lists the places left as they were; each opens its line", async () => {
    setProjectsForTests([project()], null);
    const opened: unknown[] = [];
    setEditorNav({
      open: (target) => {
        opened.push(target);
      },
    });
    baseMocks({
      citations_set_style: () =>
        change({
          adjusted: 12,
          unrecognised: [
            { file: "chapters/02.typ", chapter: "Ch 2", line: 41, text: "@khan2018[p. 4 f.]" },
            { file: "chapters/03.typ", chapter: "Ch 3", line: 12, text: "@lewis2020rag[see Table 2]" },
          ],
        }),
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    fireEvent.click(await screen.findByRole("radio", { name: /^IEEE\./ }));
    await waitFor(() => expect(lastToast()?.title).toBe("Style is now IEEE"));
    clickToastAction("Show 2 left as they were");
    expect(await screen.findByText("2 page numbers left as they were")).toBeInTheDocument();
    expect(screen.getByText("Change them by hand if IEEE needs it.")).toBeInTheDocument();
    expect(screen.getByText("@khan2018[p. 4 f.]")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /@khan2018\[p\. 4 f\.\]/ }));
    expect(opened).toEqual([{ path: "chapters/02.typ", line: 40, flash: true, center: true }]);
  });

  it("Undo reports places whose text changed after the change", async () => {
    setProjectsForTests([project()], null);
    baseMocks({
      citations_set_style: () => change({ undo_token: "tok-2" }),
      citations_undo_style: () =>
        undo({
          restored: 12,
          failed: [{ file: "chapters/02.typ", chapter: "Ch 2", line: 41, text: "@khan2018[p. 4 f.]" }],
        }),
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    fireEvent.click(await screen.findByRole("radio", { name: /^IEEE\./ }));
    await waitFor(() => expect(lastToast()?.title).toBe("Style is now IEEE"));
    clickToastAction("Undo");
    await waitFor(() => expect(lastToast()?.title).toBe("Style is back to APA"));
    expect(lastToast().meta).toBe("12 restored · 1 changed since, left as they are");
    clickToastAction("Show 1 left as it was");
    expect(await screen.findByText("1 page number could not be restored")).toBeInTheDocument();
    expect(screen.getByText("Text typed after the change stays as it is.")).toBeInTheDocument();
  });

  it("own .csl file: a good file is added and selected; a bad file keeps everything", async () => {
    setProjectsForTests([project()], null);
    dialog.open.mockResolvedValue("/tmp/uni-bonn-old.csl");
    const setCalls: string[] = [];
    mockCommands({
      citations_styles: () => STYLES,
      citations_picker: () => pickerFor("typst", "apa"),
      frontmatter_get: () => form("apa"),
      citations_hint: () => "ieee",
      citations_add_style_file: () => {
        throw { kind: "Invalid", message: "This is a dependent CSL style. Choose an independent style file", detail: null };
      },
      citations_set_style: (a) => {
        setCalls.push(a.style as string);
        return change({ new_style: a.style as string });
      },
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    fireEvent.click(await screen.findByRole("button", { name: /Add your university’s style file/ }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("This file can’t be used");
    expect(alert).toHaveTextContent("“uni-bonn-old.csl” only points to another style.");
    expect(setCalls).toEqual([]);
    expect(screen.getByRole("radio", { name: /^APA 7\./ })).toBeInTheDocument();
    expect(screen.queryByText("Your style file")).toBeNull();

    // A good file is copied, appears in its own group and is selected at once.
    clearMocks();
    dialog.open.mockResolvedValue("/tmp/uni-bonn.csl");
    mockCommands({
      citations_styles: () => STYLES,
      citations_picker: () => pickerFor("typst", "apa"),
      frontmatter_get: () => form("apa"),
      citations_hint: () => "ieee",
      citations_add_style_file: (a) => {
        expect(a.path).toBe("/tmp/uni-bonn.csl");
        return { id: "styles/uni-bonn.csl", name: "uni-bonn", path: "styles/uni-bonn.csl" };
      },
      citations_set_style: (a) => {
        setCalls.push(a.style as string);
        return change({ new_style: a.style as string });
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Choose another file…" }));
    await waitFor(() => expect(lastToast()?.title).toBe("Style is now uni-bonn"));
    expect(setCalls).toEqual(["styles/uni-bonn.csl"]);
  });

  it("template-locked sheet (18C): subtitle, greyed rows, Close only", async () => {
    setProjectsForTests([project("latex", { template_id: "acl-paper" })], null);
    let setCalls = 0;
    baseMocks(
      {
        frontmatter_get: () => form("acl"),
        citations_set_style: () => {
          setCalls += 1;
          return change();
        },
      },
      "acl",
      "latex",
      true,
    );
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1", locked: true, templateName: "ACL" });
    expect(await screen.findByText("The ACL template sets the citation style.")).toBeInTheDocument();
    const rows = await screen.findAllByRole("radio");
    expect(rows.every((r) => r.getAttribute("aria-disabled") === "true")).toBe(true);
    expect(rows.every((r) => r.tabIndex === -1)).toBe(true);
    fireEvent.click(rows[0]!);
    fireEvent.keyDown(rows[0]!, { key: "Enter" });
    expect(setCalls).toBe(0);
    expect(screen.getByRole("button", { name: "Close" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(screen.queryByRole("button", { name: /Add your university/ })).toBeNull();
  });

  it("LaTeX: installing footer, Cancel leaves the document unchanged", async () => {
    setProjectsForTests([project("latex")], null);
    let resolveStyle!: (v: StyleChange) => void;
    let undoToken: string | null = null;
    baseMocks({
      frontmatter_get: () => form("authoryear"),
      citations_hint: () => null,
      citations_picker: () => pickerFor("latex", "authoryear"),
      citations_set_style: () => new Promise<StyleChange>((resolve) => (resolveStyle = resolve)),
      citations_undo_style: (a) => {
        undoToken = a.token as string;
        return undo();
      },
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    fireEvent.click(await screen.findByRole("radio", { name: /^APA 7\./ }));
    expect(await screen.findByText("Installing the APA style…")).toBeInTheDocument();
    expect(screen.getByText(/biblatex-apa ·/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    resolveStyle(change({ new_style: "apa", undo_token: "tok-cancel" }));
    await waitFor(() => expect(undoToken).toBe("tok-cancel"));
    expect(activeToasts().some((x) => x.title === "Style is now APA")).toBe(false);
  });

  it("LaTeX offline: plain card stays in the sheet, Try Again runs the same choice", async () => {
    setProjectsForTests([project("latex")], null);
    let calls = 0;
    baseMocks({
      frontmatter_get: () => form("authoryear"),
      citations_hint: () => null,
      citations_picker: () => pickerFor("latex", "authoryear"),
      citations_set_style: () => {
        calls += 1;
        throw { kind: "Network", message: "The TeX package biblatex-apa could not be installed. Connect to the internet and try again.", detail: "offline" };
      },
    });
    mountHost();
    openCitationStyleSheet({ kind: "document", projectId: "p1" });
    fireEvent.click(await screen.findByRole("radio", { name: /^APA 7\./ }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("APA could not be installed");
    expect(alert).toHaveTextContent("You are offline. Your style stays “Author and year”.");
    fireEvent.click(screen.getByRole("button", { name: "Try Again" }));
    await waitFor(() => expect(calls).toBe(2));
  });
});
