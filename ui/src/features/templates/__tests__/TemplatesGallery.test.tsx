import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { Toolbar } from "~/shell/Toolbar";
import { setBootstrapForTests } from "~/shell/stores";
import { LATEX_TEMPLATES, TEMPLATES, TYPST_BLANK, bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { setImportErrorForScreen, TemplatesGallery } from "../TemplatesGallery";

describe("00D templates gallery", () => {
  beforeEach(() => {
    setBootstrapForTests(bootstrapFixture());
    mockCommands({ templates_list: () => TEMPLATES });
  });
  afterEach(() => {
    clearMocks();
    setImportErrorForScreen(null);
  });

  it("filters through the filter & sort menu", async () => {
    render(() => (
      <>
        <Toolbar />
        <TemplatesGallery />
      </>
    ));
    await screen.findByText("Uni Münster: Master's Thesis");
    expect(screen.getByText("5 templates · 3 from your university")).toBeInTheDocument();

    const filter = screen.getByRole("button", { name: "Filter templates" });
    expect(filter).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /Papers/ }));
    await waitFor(() => expect(screen.queryByText("Uni Münster: Master's Thesis")).toBeNull());
    expect(screen.getByText("ACL Paper")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Filter templates" })).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(screen.getByRole("button", { name: "Filter templates" }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /All/ }));
    expect(await screen.findByText("Uni Münster: Master's Thesis")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Filter templates" })).toHaveAttribute("aria-pressed", "false");
  });

  it("shows Blank Typst after Plain Report, with the Import card on the next row", async () => {
    mockCommands({ templates_list: () => [...TEMPLATES, TYPST_BLANK] });
    render(() => <TemplatesGallery />);
    expect(await screen.findByText("Blank Typst")).toBeInTheDocument();
    expect(screen.getByText("Typst · One page, start from scratch")).toBeInTheDocument();
    const keys = Array.from(document.querySelectorAll<HTMLElement>("[data-template-card]")).map((el) => el.dataset.flipKey);
    expect(keys.slice(-3)).toEqual(["plain-report", "typst-blank", "__import"]);
  });

  it("filters the gallery to LaTeX and shows the engine badge", async () => {
    mockCommands({ templates_list: () => [...TEMPLATES.filter((t) => !t.coming_soon), ...LATEX_TEMPLATES] });
    render(() => (
      <>
        <Toolbar />
        <TemplatesGallery />
      </>
    ));
    await screen.findByText("Uni Münster: Master's Thesis");
    const filter = screen.getByRole("button", { name: "Filter templates" });
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /^LaTeX/ }));
    expect(await screen.findByText("LaTeX Thesis")).toBeInTheDocument();
    expect(screen.queryByText("Uni Münster: Master's Thesis")).toBeNull();
    expect(await screen.findByText("LaTeX · 4 of 8 templates")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Filter templates" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getAllByText("LaTeX").length).toBeGreaterThan(0);
  });

  it("shows the import card's not-a-template error until the next click", async () => {
    setImportErrorForScreen("This folder has no .cls or .sty file and no main.tex.");
    render(() => <TemplatesGallery />);
    expect(await screen.findByText("Try Another…")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("This folder has no .cls or .sty file and no main.tex.");
    fireEvent.click(screen.getByRole("button", { name: /Try Another…/ }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
