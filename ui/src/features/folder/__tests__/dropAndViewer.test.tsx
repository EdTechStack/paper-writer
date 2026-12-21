import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setEditorNav } from "~/features/write/seams";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";
import type { FileDragEvent } from "../dragDrop";
import { FolderPane } from "../FolderPane";
import { FileViewer } from "../FileViewer";
import { resetExpansionMemory } from "../model";
import { demoTree } from "./fixtures";

let dropHandler: ((e: FileDragEvent) => void) | null = null;
vi.mock("../dragDrop", () => ({
  subscribeFileDrops: (h: (e: FileDragEvent) => void) => {
    dropHandler = h;
    return () => {
      dropHandler = null;
    };
  },
}));

const PID = "p1";
const session = { projectId: PID, info: () => undefined } as unknown as WriteSessionStore;

describe("Finder drops", () => {
  const imports: Record<string, unknown>[] = [];
  beforeEach(() => {
    imports.length = 0;
    resetExpansionMemory();
    localStorage.clear();
    setWriteSessionForTests(PID, session);
    mockCommands({
      files_tree: () => demoTree(),
      files_import: (a) => {
        imports.push(a);
        return (a.sources as string[]).map((s) => `${a.dir}/${s.split("/").pop()}`);
      },
    });
  });
  afterEach(() => {
    clearMocks();
    setWriteSessionForTests(PID, null);
    vi.restoreAllMocks();
  });

  it("highlights the folder under the pointer and imports images there (else into figures/)", async () => {
    render(() => <FolderPane projectId={PID} />);
    const notes = (await screen.findByRole("treeitem", { name: /^notes( |,|$)/ })) as HTMLElement;
    const refs = screen.getByRole("treeitem", { name: /^refs\.bib( |,|$)/ }) as HTMLElement;
    let under: Element = notes;
    document.elementFromPoint = () => under;

    dropHandler!({ type: "enter", paths: ["/tmp/l/Desktop/plot.png", "/tmp/l/notes.docx"], x: 10, y: 10 });
    expect(notes.className).toMatch(/dropTarget/);
    under = refs;
    dropHandler!({ type: "over", x: 10, y: 40 });
    expect(notes.className).not.toMatch(/dropTarget/);
    const figures = screen.getByRole("treeitem", { name: /^figures( |,|$)/ }) as HTMLElement;
    expect(figures.className).toMatch(/dropTarget/);

    dropHandler!({ type: "drop", paths: ["/tmp/l/Desktop/plot.png", "/tmp/l/notes.docx"], x: 10, y: 40 });
    await waitFor(() => expect(imports).toEqual([{ projectId: PID, sources: ["/tmp/l/Desktop/plot.png"], dir: "figures" }]));
    expect(figures.className).not.toMatch(/dropTarget/);
    await waitFor(() => expect(screen.getByRole("treeitem", { name: /^figures( |,|$)/ })).toHaveAttribute("aria-expanded", "true"));
  });

  it("ignores drags outside the pane and non-image files", async () => {
    render(() => <FolderPane projectId={PID} />);
    await screen.findByRole("treeitem", { name: /^notes( |,|$)/ });
    document.elementFromPoint = () => document.body;
    dropHandler!({ type: "drop", paths: ["/x/plot.png"], x: 1, y: 1 });
    const notes = screen.getByRole("treeitem", { name: /^notes( |,|$)/ }) as HTMLElement;
    document.elementFromPoint = () => notes;
    dropHandler!({ type: "enter", paths: ["/x/doc.docx"], x: 1, y: 1 });
    dropHandler!({ type: "drop", paths: ["/x/doc.docx"], x: 1, y: 1 });
    await new Promise((r) => setTimeout(r, 20));
    expect(imports).toEqual([]);
  });
});

describe("File viewer", () => {
  const opened: string[] = [];
  beforeEach(() => {
    opened.length = 0;
    mockCommands({ files_open_default: (a) => void opened.push(a.path as string) });
  });
  afterEach(() => {
    clearMocks();
    setEditorNav(null);
  });

  it("shows images via twfile:// with Insert as figure", () => {
    render(() => <FileViewer projectId={PID} path="figures/arch diagram.png" />);
    expect(screen.getByRole("img", { name: "arch diagram.png" })).toHaveAttribute("src", `twfile://${PID}/figures/arch%20diagram.png`);
    expect(screen.getByRole("button", { name: "Insert as figure" })).toBeInTheDocument();
  });

  it("other files: name, kind and Open with default app", async () => {
    render(() => <FileViewer projectId={PID} path="data/survey.xlsx" />);
    expect(screen.getByText("survey.xlsx")).toBeInTheDocument();
    expect(screen.getByText("XLSX file · can't be edited as text")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open with default app" }));
    await waitFor(() => expect(opened).toEqual(["data/survey.xlsx"]));
  });
});
