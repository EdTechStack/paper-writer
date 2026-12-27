import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { FrontMatterForm, ProjectSummary } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setProjectsForTests } from "~/shell/stores";
import { TypographySection } from "~/features/frontmatter/TypographySection";
import type { FormContext } from "~/features/frontmatter/context";
import { closeCitationStyleSheet, citationStyleSheetRequest } from "../request";
import { resetStyleTableForTests } from "../table";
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
  setProjectsForTests([], null);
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
    const row = await screen.findByRole("button", { name: /Citations: APA 7 \(Khan, 2018, p\. 4\)/ });
    expect(row).toBeInTheDocument();
    fireEvent.click(row);
    await waitFor(() => expect(citationStyleSheetRequest()?.kind).toBe("document"));
  });
});
