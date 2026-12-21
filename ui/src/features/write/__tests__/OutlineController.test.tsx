import { render, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import type { DocumentInfoDto, OutlineDto } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { projectNavHandlers } from "~/shell/projectNav";
import { OutlineController, type OutlineStore } from "../OutlineController";
import { setPreviewNav, type EditorTarget } from "../seams";

const CH = "chapters/01-introduction.tex";
const MAIN = "main.tex";

const HEADINGS: DocumentInfoDto["headings"] = [
  { level: 1, text: "Introduction", number: "1", page: 6, path: CH, offset: 0 },
  { level: 2, text: "Background", number: "1.1", page: 7, path: CH, offset: 40 },
  { level: 1, text: "Related Work", number: "2", page: 9, path: "chapters/02-related-work.tex", offset: 0 },
];

function outline(over: Partial<OutlineDto> = {}): OutlineDto {
  return {
    total_words: 0,
    top_level: 1,
    parts_before: [{ key: "abstract", label: "Abstract", files: [{ path: MAIN, label: null, offset: 142 }] }],
    parts_after: [],
    chapters: [
      {
        file: CH,
        title: "Introduction",
        number: 1,
        target_words: null,
        words: 0,
        done: false,
        sections: [{ title: "Background", level: 2, line: 3, offset: 40 }],
        missing: false,
      },
    ],
    ...over,
  };
}

function store(o: OutlineDto): OutlineStore {
  const [dto] = createSignal<OutlineDto | null>(o);
  return { outline: dto, refetch: async () => {}, chapterFor: () => undefined, set: () => {} };
}

function info(headings = HEADINGS): DocumentInfoDto {
  return {
    page_count: 10,
    headings,
    labels: [],
    figures: [],
    cited_keys: [],
    front_matter_pages: 0,
    body_words: 0,
    markers: [],
    back_matter_page: null,
  };
}

describe("Outline clicks", () => {
  const open = vi.fn<(target: EditorTarget) => void>();
  const reveal = vi.fn<(page: number) => void>();

  beforeEach(() => {
    open.mockReset();
    reveal.mockReset();
    setPreviewNav({ revealPage: reveal });
    mockCommands({ engine_document_info: () => info() });
  });
  afterEach(() => {
    clearMocks();
    setPreviewNav(null);
  });

  const mount = (o = outline()) =>
    render(() => <OutlineController projectId="p1" store={store(o)} currentFile={() => null} open={open} />);

  it("opens a part at its offset in a shared file and centres + flashes it", () => {
    mount();
    projectNavHandlers.onPart?.({ key: "abstract", title: "Abstract" });
    expect(open).toHaveBeenCalledWith({ path: MAIN, offset: 142, center: true, flash: true });
  });

  it("opens a part without an offset at the top of its file", () => {
    mount(
      outline({
        parts_before: [{ key: "abstract", label: "Abstract", files: [{ path: "abstract.tex", label: null, offset: null }] }],
      }),
    );
    projectNavHandlers.onPart?.({ key: "abstract", title: "Abstract" });
    expect(open).toHaveBeenCalledWith({ path: "abstract.tex", offset: 0 });
  });

  it("a chapter click opens the file and moves the preview to its heading page", async () => {
    mount();
    projectNavHandlers.onChapter?.({ number: 1, title: "Introduction" });
    expect(open).toHaveBeenCalledWith({ path: CH, offset: 0 });
    await waitFor(() => expect(reveal).toHaveBeenCalledWith(6));
  });

  it("uses the document's top level for the chapter heading (article sections)", async () => {
    mockCommands({ engine_document_info: () => info(HEADINGS.map((h) => (h.path === CH ? { ...h, level: h.level + 1 } : h))) });
    mount(outline({ top_level: 2 }));
    projectNavHandlers.onChapter?.({ number: 1, title: "Introduction" });
    await waitFor(() => expect(reveal).toHaveBeenCalledWith(6));
  });

  it("a section click still opens at the heading offset and reveals its page", async () => {
    mount();
    projectNavHandlers.onSection?.({ number: 1, title: "Introduction" }, 0);
    expect(open).toHaveBeenCalledWith({ path: CH, offset: 40, center: true, flash: true });
    await waitFor(() => expect(reveal).toHaveBeenCalledWith(7));
  });
});
