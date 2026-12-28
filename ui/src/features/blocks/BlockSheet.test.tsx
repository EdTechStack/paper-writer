/**
 * 19B Save as Block sheet tests: fields as chips, Make This a Field, starting
 * text, name taken, save failure, cut selection, edit mode and deep-link seeds.
 * The test double for `blocks_text_markers` stands in for the Rust rule.
 */
import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { toast } from "~/components";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type {
  Block,
  BlockCheck,
  BlockField,
  BlockMarker,
  BlockSaveOutcome,
  BlockSaveRequest,
  BlockSyntax,
  ProjectSummary,
} from "~/ipc/client";
import { setManuscriptApi } from "~/features/write/manuscriptApi";
import { setProjectsForTests } from "~/shell/stores";
import { seedBlockSheet, BlockSheetHost, needsLine } from "./BlockSheet";
import { openBlockSheet, type BlockSheetRequest } from "./seams";
import { renameMarkers, replaceMarkerOccurrence, serializeEditor, TextArea, wrapSelection } from "./fields";
import "~/features/blocks/BlockSheetScreens";
import { screenCodes } from "~/shell/screens";

const CERT_TEXT =
  "This is to certify that ⟦Name⟧ served as ⟦Designation⟧ at our school from ⟦Service period⟧. During this time, all duties were carried out reliably and with great care.";

const CERT_FIELDS: BlockField[] = [
  { name: "Designation", default: "Assistant Teacher" },
  { name: "Name" },
  { name: "Service period" },
];

/** Test double for the Rust rule: `⟦Name⟧` outside `$…$` math and backticks. */
function testMarkers(syntax: BlockSyntax, text: string): BlockMarker[] {
  const blocked: Array<[number, number]> = [];
  if (syntax !== "plain") {
    for (const re of [/\$[^$]*\$/g, /`[^`]*`/g]) {
      for (const m of text.matchAll(re)) blocked.push([m.index!, m.index! + m[0].length]);
    }
  }
  const out: BlockMarker[] = [];
  for (const m of text.matchAll(/⟦([^⟦⟧\n]+)⟧/g)) {
    const from = m.index!;
    const to = from + m[0].length;
    if (blocked.some(([a, b]) => from >= a && to <= b)) continue;
    const name = m[1]!.trim();
    if (!name || /[{}]/.test(name)) continue;
    out.push({ name, from, to });
  }
  return out;
}

function makeCheck(overrides: Partial<BlockCheck> = {}): BlockCheck {
  return {
    complete: true,
    range: { from: 0, to: 0 },
    syntax: "plain",
    text: "This is to certify that Anna Weber served as Assistant Teacher at our school.",
    suggested_name: "Experience certificate",
    needs: { citations: [], images: [], labels: [], commands: [] },
    fields: [],
    ...overrides,
  };
}

function makeBlock(overrides: Partial<Block> = {}): Block {
  return {
    id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D6",
    name: "Experience certificate",
    syntax: "plain",
    language: "en",
    text: CERT_TEXT,
    fields: CERT_FIELDS,
    created: "2026-11-04T16:20:00Z",
    updated: "2026-11-05T13:36:00Z",
    ...overrides,
  };
}

function saved(name: string, request: BlockSaveRequest): BlockSaveOutcome {
  return {
    kind: "saved",
    file: "experience-certificate.toml",
    block: {
      id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D9",
      name,
      syntax: request.draft.syntax,
      language: request.draft.language,
      text: request.draft.text,
      fields: request.draft.fields ?? [],
      created: "2026-12-27T10:00:00Z",
      updated: "2026-12-27T10:00:00Z",
    },
  };
}

let saveCalls: BlockSaveRequest[];
let saveHandler: (request: BlockSaveRequest) => BlockSaveOutcome;
let checkCalls: Array<Record<string, unknown>>;
let checkHandler: (args: Record<string, unknown>) => BlockCheck;

beforeEach(() => {
  saveCalls = [];
  checkCalls = [];
  saveHandler = (request) => saved(request.draft.name, request);
  checkHandler = () => makeCheck();
  mockCommands({
    blocks_text_markers: (args) => testMarkers(args.syntax as BlockSyntax, args.text as string),
    blocks_save: (args) => {
      const request = args.request as BlockSaveRequest;
      saveCalls.push(request);
      return saveHandler(request);
    },
    blocks_check: (args) => {
      checkCalls.push(args.request as Record<string, unknown>);
      return checkHandler(args.request as Record<string, unknown>);
    },
  });
});

afterEach(() => {
  cleanup();
  seedBlockSheet(null);
  setManuscriptApi(null);
  setProjectsForTests([], null);
  toast.clear();
  clearMocks();
  vi.restoreAllMocks();
});

async function openSheet(req: BlockSheetRequest, seed?: Parameters<typeof seedBlockSheet>[0]) {
  render(() => <BlockSheetHost />);
  if (seed) seedBlockSheet(seed);
  openBlockSheet(req);
}

function newReq(check: Partial<BlockCheck> = {}, language = "en"): BlockSheetRequest {
  return { mode: "new", check: makeCheck(check), projectId: "p1", file: "main.typ", language };
}

/** Select the first `needle` inside a text node of the text box and report it. */
function selectWords(box: HTMLElement, needle: string) {
  const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  let node: Node | null;
  while ((node = walker.nextNode())) {
    const text = node as Text;
    const at = text.data.indexOf(needle);
    if (at < 0) continue;
    const range = document.createRange();
    range.setStart(text, at);
    range.setEnd(text, at + needle.length);
    const sel = window.getSelection()!;
    sel.removeAllRanges();
    sel.addRange(range);
    fireEvent.mouseUp(box);
    return;
  }
  throw new Error(`text not found in the text box: ${needle}`);
}

/** Type literal text at the caret, the way a browser's typing does. */
function typeAtCaret(box: HTMLElement, text: string) {
  const sel = window.getSelection()!;
  let range = sel.rangeCount > 0 ? sel.getRangeAt(0) : null;
  if (!range || !box.contains(range.startContainer)) {
    range = document.createRange();
    range.selectNodeContents(box);
    range.collapse(false);
  }
  range.deleteContents();
  const node = document.createTextNode(text);
  range.insertNode(node);
  range.setStartAfter(node);
  range.collapse(true);
  sel.removeAllRanges();
  sel.addRange(range);
  fireEvent.input(box);
}

function pasteInto(box: HTMLElement, text: string) {
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", {
    value: { getData: (type: string) => (type === "text/plain" ? text : "") },
  });
  box.dispatchEvent(event);
}

async function makeField(name: string, opts: { startOn?: boolean; startingText?: string } = {}) {
  const button = await screen.findByRole("button", { name: "Make This a Field" });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  const input = await screen.findByLabelText("Field name");
  fireEvent.input(input, { target: { value: name } });
  if (opts.startOn) fireEvent.click(screen.getByRole("switch", { name: "Start with this text" }));
  if (opts.startingText !== undefined) {
    const def = screen.getByLabelText("Starting text");
    fireEvent.input(def, { target: { value: opts.startingText } });
  }
  fireEvent.click(screen.getByRole("button", { name: "Make Field" }));
}

describe("19B Save as Block sheet", () => {
  it("shows suggested name selected, text chips and the quiet needs line", async () => {
    await openSheet(newReq());
    const name = (await screen.findByLabelText("Name")) as HTMLInputElement;
    expect(name.value).toBe("Experience certificate");
    await waitFor(() => expect(document.activeElement).toBe(name));
    expect((name as HTMLInputElement).selectionStart).toBe(0);
    expect((name as HTMLInputElement).selectionEnd).toBe("Experience certificate".length);
    expect(await screen.findByRole("textbox", { name: "Block text" })).toBeInTheDocument();
    expect(screen.getByText("Plain text · English")).toBeInTheDocument();
    expect(screen.getByText("Select words that change each time to make them a field.")).toBeInTheDocument();
    expect(screen.getByText("Needs nothing else from this project.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  });

  it("shows fields as chips, never the ⟦ ⟧ markers, and uses the code font for Typst source", async () => {
    const text = "Hello ⟦Name⟧, welcome to $⟦math⟧$ and `⟦raw⟧`.";
    await openSheet(newReq({ syntax: "typst", text, fields: [{ name: "Name" }] }));
    const chip = await screen.findByRole("button", { name: /Field Name/ });
    expect(chip).toHaveTextContent("Name");
    expect(screen.queryByText("⟦Name⟧")).toBeNull();
    const box = screen.getByRole("textbox", { name: "Block text" });
    expect(box.textContent).not.toContain("⟦Name⟧");
    expect(box.textContent).toContain("⟦math⟧");
    expect(box.textContent).toContain("⟦raw⟧");
    expect(box.className).toContain("mono");
    expect(screen.getByText("Typst · English")).toBeInTheDocument();
  });

  it("renders language and long text scrolls inside the box", async () => {
    await openSheet(newReq({ text: Array.from({ length: 30 }, (_, i) => `Line ${i + 1} of a long block.`).join("\n") }, "de"));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    expect(box.style.overflowY).toBe("auto");
    expect(box.style.maxHeight).toBe("240px");
    expect(box.textContent).toContain("Line 30 of a long block.");
    expect(screen.getByText("Plain text · German")).toBeInTheDocument();
  });

  it("turns selected words into a field with Start with this text off by default", async () => {
    await openSheet(newReq());
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "Anna Weber");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    const input = await screen.findByLabelText("Field name");
    const toggle = screen.getByRole("switch", { name: "Start with this text" });
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(screen.getByText("Starts empty each time the block is used.")).toBeInTheDocument();
    fireEvent.input(input, { target: { value: "Name" } });
    fireEvent.click(screen.getByRole("button", { name: "Make Field" }));
    const chip = await screen.findByRole("button", { name: /Field Name/ });
    expect(chip).toHaveTextContent("Name");
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.text).toBe(
      "This is to certify that ⟦Name⟧ served as Assistant Teacher at our school.",
    );
    expect(saveCalls[0]!.draft.fields).toEqual([{ name: "Name", default: null }]);
  });

  it("Start with this text keeps the words as the starting text, also with special characters", async () => {
    await openSheet(newReq({ text: "Pay 50 % of #1, a_b & $5 today." }));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "50 % of #1, a_b & $5");
    await makeField("Amount", { startOn: true });
    await screen.findByRole("button", { name: /Field Amount/ });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.fields).toEqual([{ name: "Amount", default: "50 % of #1, a_b & $5" }]);
    expect(saveCalls[0]!.draft.text).toBe("Pay ⟦Amount⟧ today.");
  });

  it("shows the starting text subline with the selected words when Start with this text is on", async () => {
    await openSheet(newReq());
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "Assistant Teacher");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    fireEvent.click(await screen.findByRole("switch", { name: "Start with this text" }));
    expect(screen.getByText("“Assistant Teacher” is filled in for you.")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByLabelText("Field name"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByLabelText("Field name")).toBeNull());
    // Esc in the popover closes only the popover, not the sheet.
    expect(screen.getByLabelText("Name")).toBeInTheDocument();
  });

  it("two fields with the same name share one field definition", async () => {
    await openSheet(newReq({ text: "Anna Weber wrote this. Signed, Anna Weber." }));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "Anna Weber");
    await makeField("Name", { startOn: true });
    await screen.findByRole("button", { name: /Field Name/ });
    const box2 = screen.getByRole("textbox", { name: "Block text" });
    selectWords(box2, "Anna Weber");
    await makeField("Name");
    await waitFor(() => expect(screen.getAllByRole("button", { name: /Field Name/ })).toHaveLength(2));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.fields).toEqual([{ name: "Name", default: "Anna Weber" }]);
    expect(saveCalls[0]!.draft.text).toBe("⟦Name⟧ wrote this. Signed, ⟦Name⟧.");
  });

  it("asks the Rust rule before it lets math or code words become a field", async () => {
    await openSheet(newReq({ syntax: "typst", text: "Value $x + y$ and text.", fields: [] }));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "x + y");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(screen.getByText("Words inside math or code can’t be a field.")).toBeInTheDocument());
    expect(make).toBeDisabled();
  });

  it("lets the sheet show a field name the Rust rule refuses instead of creating a broken chip", async () => {
    await openSheet(newReq({ text: "Hello world." }));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "world");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    const input = await screen.findByLabelText("Field name");
    fireEvent.input(input, { target: { value: "bad{name}" } });
    fireEvent.click(screen.getByRole("button", { name: "Make Field" }));
    expect(await screen.findByText("That name can’t be used for a field.")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Block text" }).textContent).toBe("Hello world.");
  });

  it("renames a field, changes its starting text and turns it back into words", async () => {
    const editReq: BlockSheetRequest = { mode: "edit", block: makeBlock(), file: "experience-certificate.toml" };
    await openSheet(editReq);
    const chip = await screen.findByRole("button", { name: /Field Designation/ });
    fireEvent.click(chip);
    const nameInput = (await screen.findByLabelText("Field name")) as HTMLInputElement;
    expect(nameInput.value).toBe("Designation");
    expect(screen.getByRole("switch", { name: "Start with this text" })).toHaveAttribute("aria-checked", "true");
    expect((screen.getByLabelText("Starting text") as HTMLInputElement).value).toBe("Assistant Teacher");
    fireEvent.input(nameInput, { target: { value: "Role" } });
    fireEvent.input(screen.getByLabelText("Starting text"), { target: { value: "Senior Teacher" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Field" }));
    await screen.findByRole("button", { name: /Field Role/ });
    expect(screen.queryByRole("button", { name: /Field Designation/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.id).toBe("01JC8ZK6Q3MZ2T5YH0A1B2C3D6");
    expect(saveCalls[0]!.draft.text).toContain("⟦Role⟧");
    expect(saveCalls[0]!.draft.fields).toContainEqual({ name: "Role", default: "Senior Teacher" });
    expect(saveCalls[0]!.draft.fields).not.toContainEqual(expect.objectContaining({ name: "Designation" }));
  });

  it("turns a chip back into its starting words and drops the field when it is unused", async () => {
    await openSheet({ mode: "edit", block: makeBlock(), file: "experience-certificate.toml" });
    fireEvent.click(await screen.findByRole("button", { name: /Field Designation/ }));
    fireEvent.click(screen.getByRole("button", { name: "Turn into Words" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: /Field Designation/ })).toBeNull());
    const box = screen.getByRole("textbox", { name: "Block text. You can change the words." });
    expect(box.textContent).toContain("served as Assistant Teacher at our school");
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.text).not.toContain("⟦Designation⟧");
    expect(saveCalls[0]!.draft.text).toContain("Assistant Teacher");
    expect(saveCalls[0]!.draft.fields).not.toContainEqual(expect.objectContaining({ name: "Designation" }));
  });

  it("edit mode changes literal text and keeps existing fields and their starting texts", async () => {
    await openSheet({ mode: "edit", block: makeBlock(), file: "experience-certificate.toml" });
    expect(await screen.findByRole("heading", { name: "Edit Block" })).toBeInTheDocument();
    expect(screen.getByText("Documents that use it don’t change.")).toBeInTheDocument();
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("Experience certificate");
    const box = await screen.findByRole("textbox", { name: "Block text. You can change the words." });
    expect(box).toHaveAttribute("contenteditable", "plaintext-only");
    await waitFor(() => expect(screen.getAllByRole("button", { name: /Field / })).toHaveLength(3));
    // Edit a literal text node the way typing does.
    const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
    let node: Node | null;
    while ((node = walker.nextNode())) {
      const text = node as Text;
      if (text.data.includes("This is to certify")) {
        text.data = text.data.replace("This is to certify", "This certifies");
        break;
      }
    }
    fireEvent.input(box);
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.text).toContain("This certifies that ⟦Name⟧");
    expect(saveCalls[0]!.draft.fields).toContainEqual({ name: "Designation", default: "Assistant Teacher" });
  });

  it("name taken replaces the footer with Cancel, Replace and Keep Both; Replace saves with replace", async () => {
    let attempt = 0;
    saveHandler = (request) => {
      attempt += 1;
      if (attempt === 1) {
        return { kind: "name-taken", existing: makeBlock(), file: "experience-certificate.toml" };
      }
      return saved(request.draft.name, request);
    };
    await openSheet(newReq());
    fireEvent.click(await screen.findByRole("button", { name: "Save" }));
    expect(await screen.findByText("You already have a block called “Experience certificate”.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Replace" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Keep Both" })).toBeInTheDocument();
    expect(saveCalls[0]!.on_clash).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Replace" }));
    await waitFor(() => expect(saveCalls).toHaveLength(2));
    expect(saveCalls[1]!.on_clash).toBe("replace");
    await waitFor(() => {
      const items = toast.list().filter((item) => !item.leaving);
      expect(items.at(-1)).toMatchObject({ title: "Saved as Block", meta: "Experience certificate", tone: "success" });
    });
  });

  it("Keep Both saves with keep-both and the toast names the kept block", async () => {
    let attempt = 0;
    saveHandler = (request) => {
      attempt += 1;
      if (attempt === 1) {
        return { kind: "name-taken", existing: makeBlock(), file: "experience-certificate.toml" };
      }
      return saved("Experience certificate (2)", request);
    };
    await openSheet(newReq());
    fireEvent.click(await screen.findByRole("button", { name: "Save" }));
    fireEvent.click(await screen.findByRole("button", { name: "Keep Both" }));
    await waitFor(() => expect(saveCalls).toHaveLength(2));
    expect(saveCalls[1]!.on_clash).toBe("keep-both");
    await waitFor(() => {
      const items = toast.list().filter((item) => !item.leaving);
      expect(items.at(-1)).toMatchObject({
        title: "Saved as Block",
        meta: "Experience certificate (2)",
        tone: "success",
      });
    });
  });

  it("Cancel in the name-taken footer closes the sheet without saving", async () => {
    saveHandler = () => ({ kind: "name-taken", existing: makeBlock(), file: "experience-certificate.toml" });
    await openSheet(newReq());
    fireEvent.click(await screen.findByRole("button", { name: "Save" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByLabelText("Name")).toBeNull());
    expect(saveCalls).toHaveLength(1);
  });

  it("a failed save keeps the sheet open and shows Couldn’t save the block.", async () => {
    saveHandler = () => {
      throw { kind: "Internal", message: "Disk full", detail: null };
    };
    await openSheet(newReq());
    fireEvent.click(await screen.findByRole("button", { name: "Save" }));
    expect(await screen.findByText("Couldn’t save the block.")).toBeInTheDocument();
    expect(screen.getByText("Disk full")).toBeInTheDocument();
    expect(screen.getByLabelText("Name")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  });

  it("↩ saves from the name field", async () => {
    await openSheet(newReq());
    const name = await screen.findByLabelText("Name");
    fireEvent.keyDown(name, { key: "Enter" });
    await waitFor(() => expect(saveCalls).toHaveLength(1));
  });

  it("Esc cancels the sheet", async () => {
    await openSheet(newReq());
    const name = await screen.findByLabelText("Name");
    fireEvent.keyDown(name, { key: "Escape" });
    await waitFor(() => expect(screen.queryByLabelText("Name")).toBeNull());
    expect(saveCalls).toHaveLength(0);
  });

  it("Esc in the field popover closes only the popover", async () => {
    await openSheet(newReq());
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "Assistant Teacher");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    const fieldName = await screen.findByLabelText("Field name");
    fireEvent.keyDown(fieldName, { key: "Escape" });
    await waitFor(() => expect(screen.queryByLabelText("Field name")).toBeNull());
    expect(screen.getByLabelText("Name")).toBeInTheDocument();
  });

  it("selection cuts something in half: Extend Selection uses the range and selects it in the editor", async () => {
    const cutCheck = makeCheck({
      complete: false,
      text: "participants were #emph[recruited from",
      range: { from: 10, to: 30 },
    });
    const completeCheck = makeCheck({
      complete: true,
      text: "participants were #emph[recruited from the pool]",
      range: { from: 10, to: 47 },
      suggested_name: "Participants were recruited",
    });
    checkHandler = () => completeCheck;
    const dispatch = vi.fn();
    setManuscriptApi({
      projectId: "p1",
      ready: () => true,
      open: () => {},
      openFile: () => "chapters/03-retrieval.typ",
      back: () => {},
      forward: () => {},
      setPane: () => {},
      reveal: () => {},
      view: () => ({ dispatch, focus: vi.fn() }) as never,
      markEdited: () => {},
      fileLoaded: () => true,
      closeFile: () => {},
      openAddMenu: () => {},
    });
    await openSheet({ mode: "new", check: cutCheck, projectId: "p1", file: "chapters/03-retrieval.typ", language: "en" });
    expect(await screen.findByText("The selection stops in the middle of some formatting, so the block would be broken.")).toBeInTheDocument();
    expect(screen.queryByLabelText("Name")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Extend Selection" }));
    await waitFor(() => expect(checkCalls).toHaveLength(1));
    expect(checkCalls[0]).toMatchObject({ project_id: "p1", file: "chapters/03-retrieval.typ", from: 10, to: 30 });
    await waitFor(() => expect(dispatch).toHaveBeenCalledWith({ selection: { anchor: 10, head: 47 }, scrollIntoView: true }));
    expect(await screen.findByLabelText("Name")).toBeInTheDocument();
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("Participants were recruited");
  });

  it("deep-link seeds: name taken footer, field popover with highlighted words, edit block", async () => {
    await openSheet(newReq(), { nameTaken: true });
    expect(await screen.findByText("You already have a block called “Experience certificate”.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Keep Both" })).toBeInTheDocument();
  });

  it("deep-link 19B-field shows the words selected and Name the field on with the words as starting text", async () => {
    const literal = "This is to certify that Anna Weber served as Assistant Teacher at our school.";
    const from = literal.indexOf("Assistant Teacher");
    const to = from + "Assistant Teacher".length;
    await openSheet(newReq({ text: literal }), {
      openNewField: { from, to, name: "Designation", startOn: true },
      highlight: { from, to },
    });
    const box = await screen.findByRole("textbox", { name: "Block text" });
    expect(box.querySelector("mark")?.textContent).toBe("Assistant Teacher");
    expect((screen.getByLabelText("Field name") as HTMLInputElement).value).toBe("Designation");
    expect(screen.getByRole("switch", { name: "Start with this text" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("“Assistant Teacher” is filled in for you.")).toBeInTheDocument();
  });

  it("edit mode: Enter, type and paste then making a field rebuilds the box once with the right text", async () => {
    await openSheet({
      mode: "edit",
      block: makeBlock({ name: "Note", text: "Alpha", fields: [] }),
      file: "note.toml",
    });
    const box = await screen.findByRole("textbox", { name: "Block text. You can change the words." });
    expect(box).toHaveAttribute("contenteditable", "plaintext-only");
    fireEvent.keyDown(box, { key: "Enter" });
    typeAtCaret(box, "Beta ");
    pasteInto(box, "Gamma");
    expect(serializeEditor(box)).toBe("Alpha\nBeta Gamma");
    selectWords(box, "Gamma");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    fireEvent.input(await screen.findByLabelText("Field name"), { target: { value: "Word" } });
    fireEvent.click(screen.getByRole("button", { name: "Make Field" }));
    const chip = await screen.findByRole("button", { name: /Field Word/ });
    expect(chip).toBeInTheDocument();
    expect(box.textContent).toBe("Alpha\nBeta Word");
    expect(serializeEditor(box)).toBe("Alpha\nBeta ⟦Word⟧");
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.text).toBe("Alpha\nBeta ⟦Word⟧");
  });

  it("edit mode: deleting a chip with Backspace then making another field does not throw and keeps the text right", async () => {
    await openSheet({ mode: "edit", block: makeBlock(), file: "experience-certificate.toml" });
    const box = await screen.findByRole("textbox", { name: "Block text. You can change the words." });
    const chip = await screen.findByRole("button", { name: /Field Designation/ });
    chip.remove();
    fireEvent.input(box);
    expect(screen.queryByRole("button", { name: /Field Designation/ })).toBeNull();
    expect(serializeEditor(box)).not.toContain("Designation");
    selectWords(box, "school");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    fireEvent.input(await screen.findByLabelText("Field name"), { target: { value: "Place" } });
    fireEvent.click(screen.getByRole("button", { name: "Make Field" }));
    const place = await screen.findByRole("button", { name: /Field Place/ });
    expect(place).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Field Designation/ })).toBeNull();
    expect(box.textContent).toContain("at our Place from");
    expect(box.textContent?.match(/Place/g)).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.text).toContain("⟦Place⟧");
    expect(saveCalls[0]!.draft.text).not.toContain("⟦Designation⟧");
  });

  it("new block mode rebuilds the read-only box after stray input or composition end", async () => {
    await openSheet(newReq({ text: "Hello world." }));
    const box = await screen.findByRole("textbox", { name: "Block text" });
    expect(box.textContent).toBe("Hello world.");
    box.firstChild!.textContent = "Hallo world.";
    fireEvent.input(box);
    expect(box.textContent).toBe("Hello world.");
    box.firstChild!.textContent = "Héllo world.";
    fireEvent.compositionEnd(box);
    expect(box.textContent).toBe("Hello world.");
  });

  it("⌘↩ with the field popover open makes the field instead of saving the block", async () => {
    await openSheet(newReq());
    const box = await screen.findByRole("textbox", { name: "Block text" });
    selectWords(box, "Anna Weber");
    const make = await screen.findByRole("button", { name: "Make This a Field" });
    await waitFor(() => expect(make).toBeEnabled());
    fireEvent.click(make);
    const fieldName = await screen.findByLabelText("Field name");
    fireEvent.input(fieldName, { target: { value: "Name" } });
    fireEvent.keyDown(fieldName, { key: "Enter", metaKey: true });
    expect(await screen.findByRole("button", { name: /Field Name/ })).toBeInTheDocument();
    expect(screen.queryByLabelText("Field name")).toBeNull();
    expect(screen.getByLabelText("Name")).toBeInTheDocument();
    expect(saveCalls).toHaveLength(0);
  });

  it("cut state shows the selected text (not the extended range) in one line with an ellipsis when long", async () => {
    const selected = "participants were #emph[recruited from";
    const cutCheck = makeCheck({ complete: false, text: "participants were #emph[recruited from the whole pool]", range: { from: 0, to: 51 } });
    await openSheet({
      mode: "new",
      check: cutCheck,
      projectId: "p1",
      file: "main.typ",
      language: "en",
      selectedText: selected,
    });
    const preview = document.querySelector("[data-cut-text]") as HTMLElement;
    expect(preview.textContent).toBe(selected);

    cleanup();
    seedBlockSheet(null);
    openSheet({
      mode: "new",
      check: cutCheck,
      projectId: "p1",
      file: "main.typ",
      language: "en",
      selectedText: `  ${"long selection ".repeat(8)}\nnext line  `,
    });
    const longPreview = await waitFor(() => document.querySelector("[data-cut-text]") as HTMLElement);
    expect(longPreview.textContent).not.toContain("\n");
    expect(longPreview.textContent?.endsWith("…")).toBe(true);
  });

  it("language: en+de shows English and German and a new block is saved with the valid tag en", async () => {
    await openSheet(newReq({}, "en+de"));
    expect(await screen.findByText("Plain text · English and German")).toBeInTheDocument();
    expect(screen.queryByText(/en\+de/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.language).toBe("en");
  });

  it("language: an en+de project shows English and German even when the request passes the short tag en", async () => {
    setProjectsForTests(
      [{ id: "p1", language: "en+de", title: "Mixed project" } as unknown as ProjectSummary],
      null,
    );
    await openSheet(newReq({}, "en"));
    expect(await screen.findByText("Plain text · English and German")).toBeInTheDocument();
    expect(screen.queryByText(/en\+de/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(saveCalls).toHaveLength(1));
    expect(saveCalls[0]!.draft.language).toBe("en");
  });

  it("registers the 19B deep links", () => {
    const codes = new Set(screenCodes());
    for (const code of ["19B", "19B-field", "19B-exists", "19B-cut", "19B-edit"]) {
      expect(codes.has(code), code).toBe(true);
    }
  });
});

describe("quiet line and field text helpers", () => {
  it("names citations, images, labels, own commands and nothing else", () => {
    expect(needsLine({ citations: ["a", "b"], images: [], labels: [], commands: [] })).toBe(
      "Cites 2 papers. They must be in the other project’s library too.",
    );
    expect(needsLine({ citations: ["a"], images: [], labels: [], commands: [] })).toBe(
      "Cites 1 paper. They must be in the other project’s library too.",
    );
    expect(needsLine({ citations: [], images: ["f.png"], labels: [], commands: [] })).toBe(
      "Uses 1 image. The other project needs it too.",
    );
    expect(needsLine({ citations: [], images: [], labels: ["fig:x"], commands: [] })).toBe(
      "Points to a figure that the other document needs too.",
    );
    expect(needsLine({ citations: [], images: [], labels: [], commands: ["\\foo"] })).toBe(
      "Uses 1 command of your own. The other project must define it too.",
    );
    expect(needsLine({ citations: [], images: [], labels: [], commands: [] })).toBe(
      "Needs nothing else from this project.",
    );
  });

  it("serializeEditor adds no extra line for browser BR or DIV nodes", () => {
    const root = document.createElement("div");
    root.innerHTML = "foo<div><br></div>";
    expect(serializeEditor(root)).toBe("foo\n");
    root.innerHTML = "foo<div>bar</div><div><br></div>";
    expect(serializeEditor(root)).toBe("foo\nbar\n");
    root.innerHTML = "foo<div>bar</div><div>baz</div>";
    expect(serializeEditor(root)).toBe("foo\nbar\nbaz");
    root.innerHTML = "foo<br>bar";
    expect(serializeEditor(root)).toBe("foo\nbar");
    root.innerHTML = "<div><br></div>Xfoo";
    expect(serializeEditor(root)).toBe("\nXfoo");
    root.innerHTML = "foo<div><br></div><div><br></div>";
    expect(serializeEditor(root)).toBe("foo\n\n");
    root.innerHTML = "<br>";
    expect(serializeEditor(root)).toBe("");
  });

  it("a chip stands for the marker as written, so escaped names keep every later offset right", () => {
    const text = String.raw`Staff ⟦employee\_id⟧ from ⟦Date⟧.`;
    const first = text.indexOf("⟦");
    const second = text.lastIndexOf("⟦");
    const clicked = vi.fn();
    const { container } = render(() => (
      <TextArea
        text={text}
        markers={[
          { name: "employee_id", from: first, to: text.indexOf("⟧") + 1 },
          { name: "Date", from: second, to: text.lastIndexOf("⟧") + 1 },
        ]}
        syntax="latex"
        editable
        revision={0}
        ariaLabel="Text"
        onTextChange={() => {}}
        onSelectionChange={() => {}}
        onChipClick={clicked}
      />
    ));
    const chips = container.querySelectorAll<HTMLElement>("[data-marker-name]");
    expect(chips[0]!.textContent).toBe("employee_id");
    chips[1]!.click();
    expect(clicked).toHaveBeenCalledWith({ name: "Date", from: second, to: text.lastIndexOf("⟧") + 1 });
    expect(serializeEditor(container.querySelector<HTMLElement>("[data-block-text]")!)).toBe(text);
  });

  it("text helpers keep special characters and rename every marker occurrence", () => {
    const wrapped = wrapSelection("Pay $5 today.", 4, 6, "Amount");
    expect(wrapped).toEqual({ text: "Pay ⟦Amount⟧ today.", from: 4, to: 12 });
    expect(replaceMarkerOccurrence(wrapped.text, wrapped, "50 % {x}")).toBe("Pay 50 % {x} today.");
    const markers = testMarkers("plain", "⟦A⟧ and ⟦A⟧.");
    expect(renameMarkers("⟦A⟧ and ⟦A⟧.", markers, "A", "B")).toBe("⟦B⟧ and ⟦B⟧.");
  });
});
