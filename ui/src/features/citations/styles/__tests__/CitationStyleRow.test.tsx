import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FrontMatterForm, ProjectSummary } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setProjectsForTests } from "~/shell/stores";
import { TypographySection } from "~/features/frontmatter/TypographySection";
import type { FormContext } from "~/features/frontmatter/context";
import { toast } from "~/components";
import { closeCitationStyleSheet, citationStyleSheetRequest, resetCitationStyleRevisionForTests } from "../request";
import { resetStyleTableForTests } from "../table";
import { CitationStyleSheetHost } from "../CitationStyleSheet";
import { STYLES } from "./fixtures";

const form: FrontMatterForm = {
  template: { id: "uni-ms-thesis", name: "Uni Münster", version: "0.1.0", variant: "master", unofficial: true, disclaimer: "", update_available: null },
  fields: [],
  front_matter: [],
  chapter_count: 1,
  typography: {
    body_font: "Libertinus Serif",
    body_size: 11,
    citation_style: "apa",
    font_options: ["Libertinus Serif"],
    size_options: [11],
    citation_styles: [],
    set_by_template: false,
  },
  parse_error: null,
  path: "template.typ",
  rev: 1,
};

afterEach(() => {
  clearMocks();
  closeCitationStyleSheet();
  resetStyleTableForTests();
  resetCitationStyleRevisionForTests();
  setProjectsForTests([], null);
  toast.list().forEach((x) => toast.dismiss(x.id));
});

describe("Document Settings citations row", () => {
  it("shows the style name and example and opens the style sheet", async () => {
    mockCommands({ citations_styles: () => STYLES });
    setProjectsForTests([{ id: "p1", engine: "typst", template_id: "uni-ms-thesis", field: "Informatics" } as ProjectSummary], null);
    const ctx = {
      projectId: "p1",
      store: { form: () => form, frozen: () => false, setTypography: vi.fn() },
      onFocusField: vi.fn(),
      registerField: vi.fn(),
      flashKey: () => null,
      highlightKeys: () => [],
      mainTextPages: () => "",
      openSource: vi.fn(),
    } as unknown as FormContext;
    render(() => <TypographySection ctx={ctx} />);
    const row = await screen.findByRole("button", { name: /Citations: APA 7th \(Khan, 2018, p\. 4\)/ });
    expect(row).toBeInTheDocument();
    fireEvent.click(row);
    await waitFor(() => expect(citationStyleSheetRequest()?.kind).toBe("document"));
  });

  it("updates the row after a change and after Undo without reopening the page", async () => {
    const live = { current: "apa", rev: 1 };
    const [fm, setFm] = createSignal(form);
    const reload = () =>
      setFm({
        ...form,
        rev: ++live.rev,
        typography: { ...form.typography, citation_style: live.current },
      });
    const refetch = vi.fn(reload);
    mockCommands({
      citations_styles: () => STYLES,
      citations_picker: () => ({
        styles: STYLES.filter((s) => s.typst_name != null).map((s) => ({
          id: s.id,
          name: s.name,
          kind: s.kind,
          current: s.id === live.current,
          set_by_template: false,
        })),
        own_files: [],
        current: live.current,
        set_by_template: false,
      }),
      frontmatter_get: () => ({ ...form, rev: live.rev, typography: { ...form.typography, citation_style: live.current } }),
      citations_hint: () => null,
      citations_set_style: (a) => {
        const old = live.current;
        live.current = a.style as string;
        return { old_style: old, new_style: live.current, adjusted: 0, unrecognised: [], undo_token: "tok-row" };
      },
      citations_undo_style: () => {
        live.current = "apa";
        return { restored: 0, failed: [] };
      },
    });
    setProjectsForTests([{ id: "p1", engine: "typst", template_id: "uni-ms-thesis", field: "Informatics" } as ProjectSummary], null);
    const ctx = {
      projectId: "p1",
      store: { form: () => fm(), frozen: () => false, setTypography: vi.fn(), refetch },
      onFocusField: vi.fn(),
      registerField: vi.fn(),
      flashKey: () => null,
      highlightKeys: () => [],
      mainTextPages: () => "",
      openSource: vi.fn(),
    } as unknown as FormContext;
    render(() => (
      <>
        <TypographySection ctx={ctx} />
        <CitationStyleSheetHost />
      </>
    ));
    fireEvent.click(await screen.findByRole("button", { name: /Citations: APA 7th/ }));
    fireEvent.click(await screen.findByRole("radio", { name: /^IEEE\./ }));
    await waitFor(() => expect(screen.getByRole("button", { name: /Citations: IEEE/ })).toBeInTheDocument());
    const undo = toast.list().filter((x) => !x.leaving).at(-1)!.actions!.find((a) => a.label === "Undo");
    undo!.onClick();
    await waitFor(() => expect(screen.getByRole("button", { name: /Citations: APA 7th/ })).toBeInTheDocument());
    expect(refetch.mock.calls.length).toBeGreaterThanOrEqual(2);
  });
});
