import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Block, BlockEntry } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { toast } from "~/components/Toast";
import { BlockMenu, type BlockMenuProps } from "../BlockMenu";
import { setBlocksForTests } from "../store";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

function block(over: Partial<Block> & Pick<Block, "id" | "name">): Block {
  return {
    syntax: "plain",
    language: "en",
    text: "First line of the block.",
    fields: [],
    created: "2026-11-05T10:00:00Z",
    updated: "2026-11-05T10:00:00Z",
    ...over,
  };
}
const entry = (b: Block, file = `${b.id}.toml`): BlockEntry => ({ kind: "block", file, block: b });

const AUTHOR = block({ id: "bio", name: "Author bio", text: "Lena Hoffmann is a master’s student in computer science." });
const DECLARATION = block({
  id: "decl",
  name: "Declaration of originality",
  text: "I hereby declare that this thesis is my own work.",
});
const METHODS = block({ id: "methods", name: "Methods: participants", syntax: "typst", text: "Twenty-four participants were recruited." });
const CERT = block({
  id: "cert",
  name: "Experience certificate",
  text: "This is to certify that ⟦Name⟧ served as ⟦Designation⟧ at our school from ⟦Service period⟧.",
  fields: [{ name: "Name" }, { name: "Designation", default: "Assistant Teacher" }, { name: "Service period" }],
});
const TEX_BLOCKS = [
  block({ id: "tex1", name: "LaTeX one", syntax: "latex" }),
  block({ id: "tex2", name: "LaTeX two", syntax: "latex" }),
  block({ id: "tex3", name: "LaTeX three", syntax: "latex" }),
];
const DEMO_ENTRIES = [entry(AUTHOR, "author-bio.toml"), entry(CERT, "experience-certificate.toml"), entry(DECLARATION, "declaration-of-originality.toml"), entry(METHODS, "methods-participants.toml")];

function props(over: Partial<BlockMenuProps> = {}): BlockMenuProps {
  const anchor = document.createElement("button");
  anchor.textContent = "+";
  document.body.append(anchor);
  return {
    open: true,
    focusSearch: false,
    anchor,
    onClose: () => {},
    projectId: "p1",
    language: "en",
    engine: "typst",
    canTarget: true,
    hasSelection: false,
    newChapterLabel: "New Chapter",
    figureEnabled: true,
    onNewChapter: () => {},
    onAddFigure: () => {},
    onSaveSelection: () => {},
    onEditBlock: () => {},
    onInsertBlock: async () => ({ ok: true }),
    ...over,
  };
}

describe("BlockMenu", () => {
  afterEach(() => {
    clearMocks();
    setBlocksForTests([]);
    toast.clear();
    document.body.innerHTML = "";
    vi.restoreAllMocks();
  });

  it("opens when toggled from closed and focuses the search field for Insert Block…", async () => {
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    const p = props();
    const [open, setOpen] = createSignal(false);
    render(() => <BlockMenu {...p} open={open()} focusSearch={true} />);
    expect(screen.queryByRole("button", { name: "New Chapter" })).toBeNull();
    setOpen(true);
    const search = await screen.findByPlaceholderText("Search blocks");
    await waitFor(() => expect(search).toHaveFocus());
  });

  it("shows the one menu: chapter, figure, blocks, rows with language and field chips, save and import", async () => {
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    render(() => <BlockMenu {...props()} />);
    expect(await screen.findByRole("button", { name: "New Chapter" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add Figure…" })).toBeInTheDocument();
    expect(screen.getByText("Blocks")).toBeInTheDocument();
    expect(screen.getByPlaceholderText("Search blocks")).toHaveValue("");
    // Language first (all en), then by name.
    const rows = await screen.findAllByRole("option");
    expect(rows.map((r) => r.getAttribute("aria-label"))).toEqual([
      "Author bio, Text",
      "Declaration of originality, Text",
      "Experience certificate, Text",
      "Methods: participants, Typst",
    ]);
    expect(screen.getByText("This is to certify that")).toBeInTheDocument();
    expect(screen.getByText("Name")).toBeInTheDocument();
    expect(screen.getByText("Designation")).toBeInTheDocument();
    expect(screen.getAllByText("Text")).toHaveLength(3);
    expect(screen.getByText("Typst")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save Selection as Block…" })).toBeDisabled();
    expect(screen.getByText("Select some text first")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Import…" })).toBeInTheDocument();
  });

  it("lets keyboard users type, pick with arrows and insert with Enter", async () => {
    const onInsert = vi.fn(async () => ({ ok: true }));
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    render(() => <BlockMenu {...props({ focusSearch: true, onInsertBlock: onInsert })} />);
    const search = await screen.findByPlaceholderText("Search blocks");
    fireEvent.input(search, { target: { value: "cert" } });
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(1));
    const options = screen.getAllByRole("option");
    expect(options[0]).toHaveAttribute("aria-label", "Experience certificate, Text");
    await waitFor(() => expect(search).toHaveAttribute("aria-activedescendant", options[0]!.id));
    fireEvent.keyDown(search, { key: "Enter" });
    await waitFor(() => expect(onInsert).toHaveBeenCalledWith("experience-certificate.toml", CERT));
  });

  it("shows the no-result line for a query that matches nothing", async () => {
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    render(() => <BlockMenu {...props({ focusSearch: true })} />);
    const search = await screen.findByPlaceholderText("Search blocks");
    fireEvent.input(search, { target: { value: "ethics" } });
    expect(await screen.findByText("No block matches “ethics”.")).toBeInTheDocument();
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });

  it("hides other-engine blocks and counts them in one quiet line", async () => {
    mockCommands({ blocks_list: () => [...DEMO_ENTRIES, ...TEX_BLOCKS.map((b) => entry(b))] });
    render(() => <BlockMenu {...props({ engine: "typst" })} />);
    expect(await screen.findByText("3 LaTeX blocks are not shown")).toBeInTheDocument();
    expect(screen.queryByText("LaTeX one")).toBeNull();
    expect(screen.getAllByRole("option")).toHaveLength(4);
  });

  it("shows the empty state that explains blocks with one example", async () => {
    mockCommands({ blocks_list: () => [] });
    render(() => <BlockMenu {...props()} />);
    expect(await screen.findByText("Write it once, insert it anywhere")).toBeInTheDocument();
    expect(screen.getByText("For example · Author bio")).toBeInTheDocument();
    expect(screen.getByText(/Lena Hoffmann is a master’s student in computer science at the Technical University of Munich/)).toBeInTheDocument();
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });

  it("lists damaged and newer files with Show in Finder and never lets them be inserted", async () => {
    const reveal = vi.fn(() => null);
    mockCommands({
      blocks_list: () => [
        ...DEMO_ENTRIES,
        { kind: "newer", file: "reply.toml", schema: 2, name: "Reply to reviewers" },
        { kind: "damaged", file: "cover-letter-opening.toml", reason: "bad toml" },
      ],
      blocks_reveal: reveal,
    });
    const onInsert = vi.fn(async () => ({ ok: true }));
    render(() => <BlockMenu {...props({ onInsertBlock: onInsert })} />);
    expect(await screen.findByText("cover-letter-opening")).toBeInTheDocument();
    expect(screen.getByText("This file is damaged")).toBeInTheDocument();
    expect(screen.getByText("Reply to reviewers")).toBeInTheDocument();
    expect(screen.getByText("Made with a newer version")).toBeInTheDocument();
    const revealButtons = screen.getAllByRole("button", { name: "Show in Finder" });
    expect(revealButtons).toHaveLength(2);
    fireEvent.click(revealButtons[0]!);
    await waitFor(() => expect(reveal).toHaveBeenCalledWith({ file: "reply.toml" }));
    // Only the four good blocks are options.
    expect(screen.getAllByRole("option")).toHaveLength(4);
    expect(onInsert).not.toHaveBeenCalled();
  });

  it("greys out figure, blocks and Save Selection when no Typst/LaTeX file is open", async () => {
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    render(() => (
      <BlockMenu
        {...props({ canTarget: false, figureEnabled: false, hasSelection: false, newChapterLabel: "New Section" })}
      />
    ));
    expect(await screen.findByRole("button", { name: "New Section" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Add Figure…" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Open a text file first")).toBeInTheDocument();
    expect(screen.queryByPlaceholderText("Search blocks")).toBeNull();
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(4));
    for (const row of screen.getAllByRole("option")) expect(row).toBeDisabled();
    const save = screen.getByRole("button", { name: "Save Selection as Block…" });
    expect(save).toBeDisabled();
    expect(screen.queryByText("Select some text first")).toBeNull();
    expect(screen.getByRole("button", { name: "Import…" })).toBeEnabled();
  });

  it("runs Save Selection as Block… only with a selection, and closes for New Chapter", async () => {
    mockCommands({ blocks_list: () => DEMO_ENTRIES });
    const onSave = vi.fn();
    const onClose = vi.fn();
    const onNewChapter = vi.fn();
    const p = props({ hasSelection: true, onSaveSelection: onSave, onClose, onNewChapter });
    render(() => <BlockMenu {...p} />);
    const save = await screen.findByRole("button", { name: "Save Selection as Block…" });
    expect(save).toBeEnabled();
    expect(screen.queryByText("Select some text first")).toBeNull();
    fireEvent.click(save);
    expect(onClose).toHaveBeenCalled();
    expect(onSave).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "New Chapter" }));
    expect(onNewChapter).toHaveBeenCalledWith(p.anchor);
  });

  it("row menu: Edit…, Show in Finder, Duplicate, and Delete with an Undo toast", async () => {
    const save = vi.fn(() => ({ kind: "saved", block: CERT, file: "copy.toml" }));
    const del = vi.fn(() => ({ token: "tok", id: "cert", name: "Experience certificate", file: "experience-certificate.toml" }));
    const undo = vi.fn(() => CERT);
    const reveal = vi.fn(() => null);
    mockCommands({
      blocks_list: () => DEMO_ENTRIES,
      blocks_save: save,
      blocks_delete: del,
      blocks_undo_delete: undo,
      blocks_reveal: reveal,
    });
    const onEdit = vi.fn();
    const onClose = vi.fn();
    render(() => <BlockMenu {...props({ onEditBlock: onEdit, onClose })} />);
    const more = await screen.findByRole("button", { name: "More actions for Experience certificate" });
    fireEvent.click(more);
    expect(onClose).toHaveBeenCalled();
    await waitFor(() =>
      expect(screen.getAllByRole("menuitem").map((m) => m.textContent)).toEqual([
        "Edit…",
        "Duplicate",
        "Show in Finder",
        "Delete",
      ]),
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "Edit…" }));
    expect(onEdit).toHaveBeenCalledWith("experience-certificate.toml", CERT);

    // Duplicate
    await waitFor(() => expect(screen.queryAllByRole("menuitem")).toHaveLength(0));
    fireEvent.click(await screen.findByRole("button", { name: "More actions for Experience certificate" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Duplicate" }));
    await waitFor(() => expect(save).toHaveBeenCalled());
    expect((save.mock.calls[0] as unknown[])[0]).toMatchObject({ request: { draft: { name: "Experience certificate" }, on_clash: "keep-both" } });

    // Delete → toast with Undo
    await waitFor(() => expect(screen.queryAllByRole("menuitem")).toHaveLength(0));
    fireEvent.click(await screen.findByRole("button", { name: "More actions for Experience certificate" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Delete" }));
    await waitFor(() => expect(del).toHaveBeenCalledWith({ id: "cert" }));
    await waitFor(() => expect(toast.list().some((t) => t.title === "Block moved to the Trash")).toBe(true));
    const item = toast.list().find((t) => t.title === "Block moved to the Trash")!;
    expect(item.actions?.[0]?.label).toBe("Undo");
    item.actions![0]!.onClick();
    await waitFor(() => expect(undo).toHaveBeenCalledWith({ token: "tok" }));
  });

  it("Import… sends picked files to blocks_import and shows the damaged-file toast", async () => {
    vi.mocked(openDialog).mockResolvedValue(["/tmp/broken.toml"]);
    let got: unknown;
    mockCommands({
      blocks_list: () => DEMO_ENTRIES,
      blocks_import: (args) => {
        got = args;
        return [{ source: "/tmp/broken.toml", outcome: { kind: "damaged", reason: "bad toml" } }];
      },
    });
    render(() => <BlockMenu {...props()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Import…" }));
    await waitFor(() => expect(got).toEqual({ paths: ["/tmp/broken.toml"] }));
    await waitFor(() => expect(toast.list().some((t) => t.title === "Couldn’t import that file")).toBe(true));
  });

  it("opens 200 blocks within 100 ms and only the list scrolls", async () => {
    const many = Array.from({ length: 200 }, (_, i) =>
      entry(block({ id: `b${i}`, name: `Block ${String(i).padStart(3, "0")}`, text: `Text number ${i}` }), `block-${i}.toml`),
    );
    setBlocksForTests(many);
    mockCommands({ blocks_list: () => many });
    const p = props();
    const [open, setOpen] = createSignal(false);
    render(() => <BlockMenu {...p} open={open()} />);
    const t0 = performance.now();
    setOpen(true);
    const elapsed = performance.now() - t0;
    const rendered = document.querySelectorAll("[data-block-row]");
    expect(rendered.length).toBeGreaterThan(5);
    expect(rendered.length).toBeLessThan(200);
    expect(elapsed).toBeLessThan(100);
    // The scroll area is the block list; the header and actions stay outside it.
    const list = document.getElementById("block-menu-list")!;
    expect(list.className).toContain("list");
    expect(screen.getByRole("button", { name: "New Chapter" }).closest("#block-menu-list")).toBeNull();
    expect(screen.getByRole("button", { name: "Import…" }).closest("#block-menu-list")).toBeNull();
    // Scrolling reaches the rest of the 200 rows.
    list.scrollTop = 199 * 49;
    fireEvent.scroll(list);
    expect(await screen.findByText("Block 199")).toBeInTheDocument();
  });
});
