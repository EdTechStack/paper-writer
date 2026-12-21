import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { FrontMatterForm, LatexSpec, ProjectSummary } from "~/ipc/client";
import { setWriteSessionForTests } from "~/features/write/session";
import { setProjectsForTests } from "~/shell/stores";
import { FrontMatterScreen } from "../FrontMatterView";
import { demoInfo, latexForm } from "./fixtures";

vi.mock("~/features/preview", () => ({
  PreviewPane: (p: { header?: unknown }) => <div data-testid="preview">{p.header as never}</div>,
}));
vi.mock("~/features/write/TypstEditor", () => ({
  TypstEditor: (p: { path: string }) => <div data-testid="typst-editor">{p.path}</div>,
}));

const PID = "p-latex";

const project: ProjectSummary = {
  id: PID,
  path: "/tmp/latex-thesis",
  title: "When to Retrieve",
  short_title: null,
  kind: "masters-thesis",
  status: "writing",
  engine: "latex",
  engine_version: "tex-2026",
  template_id: "latex-thesis",
  template_variant: "master",
  language: "en",
  field: null,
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
};

function session() {
  const [compile] = createSignal({
    project_id: PID,
    rev: 1,
    ok: true,
    duration_ms: 10,
    pages: [{ hash: "0".repeat(32), width_pt: 595, height_pt: 842 }],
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

describe("04A-tex Document Settings", () => {
  let form: FrontMatterForm;
  let writes: Array<{ spec: LatexSpec; version: string }>;
  let setField: (a: Record<string, unknown>) => unknown;
  beforeEach(() => {
    setField = () => form;
    form = latexForm();
    writes = [];
    session();
    setProjectsForTests([project], null);
    mockCommands({
      frontmatter_get: () => form,
      frontmatter_set_compiler: (a) => {
        writes.push({ spec: a.spec as LatexSpec, version: a.version as string });
        form = {
          ...form,
          rev: form.rev + 1,
          latex: { ...form.latex!, spec: a.spec as LatexSpec, version: a.version as string },
        };
        return form;
      },
      frontmatter_set_field: (a) => setField(a),
      frontmatter_set_front_matter: () => form,
      frontmatter_set_typography: () => form,
      engine_document_info: () => demoInfo({ markers: [] }),
      engine_jump_from_cursor: () => [],
      engine_jump_from_click: () => null,
    });
  });
  afterEach(() => {
    clearMocks();
    setProjectsForTests([], null);
    setWriteSessionForTests(PID, null);
  });

  it("writes settings.tex and shows the Compiler section", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    expect(await screen.findByDisplayValue(/^When to Retrieve/)).toBeInTheDocument();
    expect(screen.getByText("settings.tex")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open settings.tex" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Compiler" })).toBeInTheDocument();
    expect(screen.getByText("LuaLaTeX · fonts from your Mac")).toBeInTheDocument();
    expect(screen.getByText("Biber")).toBeInTheDocument();
    expect(screen.getByText("2026 · kept until you change it")).toBeInTheDocument();
    expect(screen.getByText("Author–year (Hoffmann 2026)")).toBeInTheDocument();
  });

  it("keeps what was typed while the field has focus, though the saved value comes back trimmed", async () => {
    const saved: unknown[] = [];
    setField = (a) => {
      saved.push(a.value);
      const v = (a.value as { value: string }).value.trim();
      form = {
        ...form,
        rev: form.rev + 1,
        fields: form.fields.map((f) => (f.key === a.key ? { ...f, value: { kind: "text", value: v } } : f)),
      };
      return form;
    };
    render(() => <FrontMatterScreen projectId={PID} />);
    const title = (await screen.findByDisplayValue(/^When to Retrieve/)) as HTMLTextAreaElement;
    fireEvent.focus(title);
    fireEvent.input(title, { target: { value: "When to Retrieve " } });
    await waitFor(() => expect(saved).toHaveLength(1));
    await new Promise((r) => setTimeout(r, 20));
    expect(title.value).toBe("When to Retrieve ");
    fireEvent.blur(title);
    await waitFor(() => expect(title.value).toBe("When to Retrieve"));
  });

  it("a value written on two lines keeps its line break; ⇧↩ adds one, ↩ commits", async () => {
    const saved: unknown[] = [];
    form = latexForm({
      fields: latexForm().fields.map((f) =>
        f.key === "author"
          ? { ...f, multiline: true, value: { kind: "text", value: "Lena Hoffmann\nUniversity of Münster" } }
          : f,
      ),
    });
    setField = (a) => (saved.push(a.value), form);
    render(() => <FrontMatterScreen projectId={PID} />);
    // (the default matcher normalizes the line break to a space)
    const author = (await screen.findByDisplayValue(/^Lena Hoffmann University/)) as HTMLTextAreaElement;
    expect(author.value).toBe("Lena Hoffmann\nUniversity of Münster");
    fireEvent.focus(author);
    fireEvent.input(author, { target: { value: "Lena Hoffmann\nUniversity of Münster, Germany" } });
    await waitFor(() =>
      expect(saved).toEqual([{ kind: "text", value: "Lena Hoffmann\nUniversity of Münster, Germany" }]),
    );
    expect(fireEvent.keyDown(author, { key: "Enter", shiftKey: true })).toBe(true); // not prevented: the textarea adds the break
    expect(fireEvent.keyDown(author, { key: "Enter" })).toBe(false);
  });

  it("names the file it opens (main.tex for a foreign document)", async () => {
    form = latexForm({ path: "main.tex" });
    render(() => <FrontMatterScreen projectId={PID} />);
    expect(await screen.findByRole("button", { name: "Open main.tex" })).toBeInTheDocument();
  });

  it("renders detected foreign parts without drag handles", async () => {
    form = latexForm({ front_matter: latexForm().front_matter.map((r) => ({ ...r, movable: false })) });
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    expect(screen.queryByRole("button", { name: /^Move / })).toBeNull();
    expect(screen.queryByText("Drag to reorder")).toBeNull();
  });

  it("keeps the drag hint when parts can move", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    expect(screen.getByText("Drag to reorder")).toBeInTheDocument();
  });

  it("changes compiler, bibliography and TeX version through frontmatter_set_compiler", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByRole("button", { name: /Compiler: LuaLaTeX/ }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /pdfLaTeX/ }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]!.spec).toEqual({ compiler: "pdflatex", bibliography: "biber", shell_escape: false });
    expect(writes[0]!.version).toBe("tex-2026");

    fireEvent.click(screen.getByRole("button", { name: /Bibliography: Biber/ }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /BibTeX/ }));
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]!.spec).toEqual({ compiler: "pdflatex", bibliography: "bibtex", shell_escape: false });
  });

  it("confirms before turning shell escape on, with Cancel as the default", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByRole("switch", { name: "Allow shell escape" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Allow shell escape for this document?" });
    expect(dialog).toHaveTextContent("Lets this document run programs on your Mac.");
    expect(dialog.querySelector('img[src="/brand/app-icon-white.svg"]')).not.toBeNull();
    const cancel = screen.getByRole("button", { name: "Cancel" });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    fireEvent.keyDown(dialog, { key: "Enter" });
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(writes).toHaveLength(0);

    fireEvent.click(screen.getByRole("switch", { name: "Allow shell escape" }));
    fireEvent.click(await screen.findByRole("button", { name: "Turn On" }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]!.spec.shell_escape).toBe(true);
    expect(screen.getByRole("switch", { name: "Allow shell escape" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("turns shell escape off without a confirmation", async () => {
    form = latexForm();
    form = {
      ...form,
      latex: { ...form.latex!, spec: { ...form.latex!.spec, shell_escape: true } },
    };
    render(() => <FrontMatterScreen projectId={PID} />);
    await screen.findByDisplayValue(/^When to Retrieve/);
    fireEvent.click(screen.getByRole("switch", { name: "Allow shell escape" }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]!.spec.shell_escape).toBe(false);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows macro values as code with Edit in source opening settings.tex", async () => {
    render(() => <FrontMatterScreen projectId={PID} />);
    expect(await screen.findByText("\\textsc{University name}")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Edit in source" }));
    expect(await screen.findByTestId("typst-editor")).toHaveTextContent("settings.tex");
    expect(screen.getByRole("radio", { name: "LaTeX" })).toHaveAttribute("aria-checked", "true");
  });
});
