import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { FileNode, WriteSession } from "~/ipc/client";
import { setEditorNav, setOpenFile, type EditorTarget } from "~/features/write/seams";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";
import { FolderPane } from "../FolderPane";
import { folderApi } from "../api";
import { resetExpansionMemory } from "../model";
import { demoTree } from "./fixtures";

const PID = "p1";

function fakeSession(): WriteSessionStore {
  const info: WriteSession = {
    project_id: PID,
    root: "/tmp/lena/Thesis/retrieval-augmented-lms",
    main: "main.typ",
    files: [],
    typst_version: "0.14.1",
    engine_installed: true,
    read_only: false,
    last_compile: null,
    ui_state: null,
  };
  return {
    projectId: PID,
    info: () => info,
    error: () => null,
    compile: () => null,
    status: () => "idle",
    packages: () => [],
    diagnostics: () => [],
    reload: async () => {},
  };
}

type Call = { cmd: string; args: Record<string, unknown> };

describe("Folder pane", () => {
  let calls: Call[];
  let tree: FileNode[];
  let opened: EditorTarget[];

  beforeEach(() => {
    calls = [];
    opened = [];
    tree = demoTree();
    resetExpansionMemory();
    localStorage.clear();
    setWriteSessionForTests(PID, fakeSession());
    setEditorNav({ open: (t) => void opened.push(t) });
    mockIPC(
      (cmd, args) => {
        const a = (args ?? {}) as Record<string, unknown>;
        calls.push({ cmd, args: a });
        switch (cmd) {
          case "files_tree":
            return tree;
          case "files_rename":
            return a.to;
          case "files_create":
            return a.path;
          case "files_import":
            return [`${a.dir}/plot.png`];
          case "files_trash":
          case "files_reveal":
          case "files_quick_look":
            return null;
          default:
            throw `unmocked command: ${cmd}`;
        }
      },
      { shouldMockEvents: true },
    );
  });
  afterEach(() => {
    clearMocks();
    setWriteSessionForTests(PID, null);
    setEditorNav(null);
    setOpenFile(null);
  });

  const count = (cmd: string) => calls.filter((c) => c.cmd === cmd).length;
  // Row names include their detail ("refs.bib, 17 references") for VoiceOver.
  const item = (name: string) =>
    screen.getByRole("treeitem", { name: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}( |,|$)`) });
  const row = (name: string) => item(name) as HTMLElement;
  const renderPane = async () => {
    render(() => <FolderPane projectId={PID} />);
    await screen.findByRole("treeitem", { name: /^refs\.bib/ });
    return screen.getByRole("tree", { name: "Project files" });
  };

  it("renders the sorted tree with chapters/ expanded, details and the header path", async () => {
    await renderPane();
    const names = screen.getAllByRole("treeitem").map((el) => el.getAttribute("aria-label")!.split(/[ ,]/)[0]!);
    expect(names).toEqual([
      "chapters",
      "01-introduction.typ",
      "02-background.typ",
      "03-retrieval.typ",
      "figures",
      "notes",
      "dictionary.txt",
      "main.typ",
      "refs.bib",
      "template.typ",
      "thesis.toml",
    ]);
    expect(item("chapters")).toHaveAttribute("aria-expanded", "true");
    expect(item("figures")).toHaveAttribute("aria-expanded", "false");
    expect(item("03-retrieval.typ")).toHaveAttribute("aria-level", "2");
    expect(row("refs.bib")).toHaveTextContent("17 references");
    expect(row("03-retrieval.typ")).toHaveTextContent("Retrieval Strategies");
    expect(screen.getByText("/tmp/lena/Thesis/retrieval-augmented-lms")).toBeInTheDocument();
    expect(screen.getByText("Double-click to open · Drag images into figures/")).toBeInTheDocument();
  });

  it("highlights the open file and selects on single click", async () => {
    setOpenFile({ projectId: PID, path: "chapters/03-retrieval.typ" });
    await renderPane();
    expect(item("03-retrieval.typ")).toHaveAttribute("aria-current", "page");
    fireEvent.pointerDown(row("refs.bib"), { button: 0 });
    expect(item("refs.bib")).toHaveAttribute("aria-selected", "true");
    expect(item("03-retrieval.typ")).toHaveAttribute("aria-selected", "false");
    expect(opened).toEqual([]);
  });

  it("expands and collapses folders with the chevron and keeps it per project", async () => {
    await renderPane();
    const chevron = row("figures").querySelector("span > span") as HTMLElement;
    fireEvent.pointerDown(chevron, { button: 0 });
    await screen.findByRole("treeitem", { name: "arch.png" });
    expect(item("figures")).toHaveAttribute("aria-expanded", "true");
    expect(JSON.parse(localStorage.getItem(`tw:folder-expanded:${PID}`)!)).toEqual(["chapters", "figures"]);
    fireEvent.pointerDown(row("chapters").querySelector("span > span")!, { button: 0 });
    expect(item("chapters")).toHaveAttribute("aria-expanded", "false");
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: "01-introduction.typ" })).toBeNull());
  });

  it("shows a dashed drop zone inside an expanded empty folder (09S)", async () => {
    tree = demoTree().map((n) => (n.path === "figures" ? { ...n, children: [], detail: "0" } : n));
    await renderPane();
    fireEvent.pointerDown(row("figures").querySelector("span > span") as HTMLElement, { button: 0 });
    expect(await screen.findByText("This folder is empty.")).toBeInTheDocument();
    expect(screen.getByText("Drop images here to use them as figures.")).toBeInTheDocument();
  });

  it("navigates with the keyboard: ↑↓ move, →/← expand/collapse, ↩ opens, Space Quick Look", async () => {
    const t = await renderPane();
    t.focus();
    fireEvent.keyDown(t, { key: "ArrowDown" });
    expect(item("chapters")).toHaveAttribute("aria-selected", "true");
    expect(t.getAttribute("aria-activedescendant")).toBe(item("chapters").id);
    fireEvent.keyDown(t, { key: "ArrowLeft" });
    expect(item("chapters")).toHaveAttribute("aria-expanded", "false");
    fireEvent.keyDown(t, { key: "ArrowRight" });
    expect(item("chapters")).toHaveAttribute("aria-expanded", "true");
    fireEvent.keyDown(t, { key: "ArrowRight" });
    expect(item("01-introduction.typ")).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(t, { key: "ArrowDown" });
    fireEvent.keyDown(t, { key: "Enter" });
    expect(opened).toEqual([{ path: "chapters/02-background.typ" }]);
    fireEvent.keyDown(t, { key: " " });
    await waitFor(() => expect(calls.find((c) => c.cmd === "files_quick_look")?.args.path).toBe("chapters/02-background.typ"));
    fireEvent.keyDown(t, { key: "ArrowLeft" });
    expect(item("chapters")).toHaveAttribute("aria-selected", "true");
  });

  it("opens files on double-click through editorNav (folders toggle)", async () => {
    await renderPane();
    fireEvent.dblClick(row("refs.bib"));
    expect(opened).toEqual([{ path: "refs.bib" }]);
    fireEvent.dblClick(row("notes"));
    expect(item("notes")).toHaveAttribute("aria-expanded", "true");
    expect(opened).toHaveLength(1);
  });

  it("context menu: Open, Reveal in Finder, inline Rename, New file", async () => {
    await renderPane();
    fireEvent.contextMenu(row("refs.bib"), { clientX: 100, clientY: 200 });
    const menu = await screen.findByRole("menu", { name: "Actions for refs.bib" });
    expect(within(menu).getAllByRole("menuitem").map((m) => m.textContent?.replace(/[↩⌘⌫]/g, ""))).toEqual([
      "Open",
      "New file",
      "New folder",
      "Rename",
      "Reveal in Finder",
      "Move to Trash",
    ]);
    fireEvent.click(within(menu).getByText("Reveal in Finder"));
    await waitFor(() => expect(calls.find((c) => c.cmd === "files_reveal")?.args).toEqual({ projectId: PID, path: "refs.bib" }));

    fireEvent.contextMenu(row("refs.bib"), { clientX: 100, clientY: 200 });
    fireEvent.click(within(await screen.findByRole("menu", { name: "Actions for refs.bib" })).getByText("Rename"));
    const input = await screen.findByRole("textbox", { name: "Name" });
    expect((input as HTMLInputElement).selectionEnd).toBe(4);
    fireEvent.input(input, { target: { value: "references.bib" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(calls.find((c) => c.cmd === "files_rename")?.args).toEqual({ projectId: PID, from: "refs.bib", to: "references.bib" }));

    fireEvent.contextMenu(row("02-background.typ"), { clientX: 100, clientY: 200 });
    fireEvent.click(within(await screen.findByRole("menu", { name: "Actions for 02-background.typ" })).getByText("New file"));
    const field = await screen.findByRole("textbox", { name: "Name" });
    expect((field as HTMLInputElement).value).toBe("untitled.typ");
    fireEvent.input(field, { target: { value: "appendix.typ" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() =>
      expect(calls.find((c) => c.cmd === "files_create")?.args).toEqual({ projectId: PID, path: "chapters/appendix.typ", isDir: false }),
    );
  });

  it("context menu on empty space targets the project root", async () => {
    const t = await renderPane();
    fireEvent.contextMenu(t, { clientX: 100, clientY: 600 });
    const menu = await screen.findByRole("menu", { name: "Folder actions" });
    expect(within(menu).queryByText("Rename")).toBeNull();
    fireEvent.click(within(menu).getByText("Reveal in Finder"));
    await waitFor(() => expect(calls.find((c) => c.cmd === "files_reveal")?.args).toEqual({ projectId: PID, path: null }));
  });

  it("⌘⌫ asks once, then moves to the Trash", async () => {
    const t = await renderPane();
    fireEvent.pointerDown(row("thesis.toml"), { button: 0 });
    fireEvent.keyDown(t, { key: "Backspace", metaKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Move to Trash" });
    expect(dialog).toHaveTextContent("Move “thesis.toml” to the Trash?");
    expect(count("files_trash")).toBe(0);
    fireEvent.click(within(dialog).getByRole("button", { name: "Move to Trash" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "files_trash")?.args).toEqual({ projectId: PID, path: "thesis.toml" }));
  });

  it("refetches on fs://changed for this project, keeping expansion and selection", async () => {
    await renderPane();
    fireEvent.pointerDown(row("refs.bib"), { button: 0 });
    expect(count("files_tree")).toBe(1);
    tree = [...demoTree(), { name: "appendix.typ", path: "appendix.typ", is_dir: false, kind: "typ", detail: null, children: [] }];
    await emit("fs://changed", { project_id: "other", paths: ["x"] });
    await emit("fs://changed", { project_id: PID, paths: ["appendix.typ"] });
    await emit("outline://changed", { project_id: PID });
    await screen.findByRole("treeitem", { name: "appendix.typ" });
    expect(count("files_tree")).toBe(2);
    expect(item("refs.bib")).toHaveAttribute("aria-selected", "true");
    expect(item("chapters")).toHaveAttribute("aria-expanded", "true");
    expect(folderApi()?.ready()).toBe(true);
  });
});
