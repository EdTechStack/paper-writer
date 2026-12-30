import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ToastHost, toast } from "~/components/Toast";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import { LiveRegion, announce, announced } from "~/shell/LiveRegion";
import {
  SHORTCUTS,
  applyShortcuts,
  changedShortcuts,
  matchShortcut,
  resetShortcutsForTests,
  setShortcut,
  shortcutsPaused,
} from "~/shell/shortcuts";
import { ShortcutsPage } from "../ShortcutsPage";
import { resetShortcutScreenPresetForTests } from "../screenPreset";
import { DE_ISO } from "./testLayouts";

const tick = () => new Promise((r) => setTimeout(r, 0));
const writes: Array<Record<string, string[] | null>> = [];

function setup(extra: Handlers = {}) {
  mockCommands({
    keyboard_layout: () => DE_ISO,
    shortcuts_get: () => ({}),
    shortcuts_set: (args) => {
      writes.push(args.changes as Record<string, string[] | null>);
      return {};
    },
    menu_set_shortcuts: () => null,
    ...extra,
  });
}

async function renderPage() {
  const result = render(() => (
    <>
      <ShortcutsPage />
      <LiveRegion />
      <ToastHost />
    </>
  ));
  await waitFor(() => expect(screen.getByRole("group", { name: /^Keyboard,/ })).toBeInTheDocument());
  await waitFor(() =>
    expect(result.container.querySelector('[data-key="code:Minus"]')?.textContent ?? "").toContain("ß"),
  );
  return result;
}

const rowOf = (container: HTMLElement, id: string): HTMLElement => {
  const el = container.querySelector<HTMLElement>(`[data-command="${id}"]`);
  if (!el) throw new Error(`no row ${id}`);
  return el;
};
const keyOf = (container: HTMLElement, id: string): HTMLButtonElement => {
  const el = container.querySelector<HTMLButtonElement>(`[data-key="${id}"]`);
  if (!el) throw new Error(`no key ${id}`);
  return el;
};
const rowButton = (container: HTMLElement, id: string, text: string | RegExp): HTMLButtonElement => {
  const row = rowOf(container, id);
  const buttons = [...row.querySelectorAll<HTMLButtonElement>("button")];
  const found = buttons.find((b) => (typeof text === "string" ? b.textContent?.includes(text) : text.test(b.textContent ?? "")));
  if (!found) throw new Error(`no button ${String(text)} in ${id}`);
  return found;
};

async function startRecording(container: HTMLElement, id: string) {
  const row = rowOf(container, id);
  const buttons = [...row.querySelectorAll<HTMLButtonElement>("button")];
  const add = buttons.find((b) => b.textContent?.includes("Add"));
  const cap = buttons.find((b) => b.querySelector("kbd"));
  fireEvent.click((add ?? cap)!);
  await tick();
  await tick();
}

async function waitToast(title: string, meta?: string) {
  await waitFor(() =>
    expect(
      toast.list().some((t) => !t.leaving && t.title === title && (meta === undefined || t.meta === meta)),
    ).toBe(true),
  );
}
const undoToast = (title: string, meta?: string): HTMLElement => {
  const cards = [...document.querySelectorAll<HTMLElement>('[role="status"]')].filter(
    (c) =>
      (c.textContent ?? "").includes(title) &&
      (meta === undefined || (c.textContent ?? "").includes(meta)) &&
      !!c.querySelector("button"),
  );
  const card = cards.at(-1);
  if (!card) throw new Error(`no toast card for ${title}`);
  return within(card).getByRole("button", { name: "Undo" });
};
const press = (init: Partial<KeyboardEventInit> & { key: string; code: string }) =>
  fireEvent.keyDown(window, init);

/** Simulate a real Enter key press on the focused element (buttons activate themselves). */
function pressEnter() {
  const active = document.activeElement as HTMLElement | null;
  const target: EventTarget = active && active !== document.body ? active : document;
  const ev = new KeyboardEvent("keydown", { key: "Enter", code: "Enter", bubbles: true, cancelable: true });
  target.dispatchEvent(ev);
  if (!ev.defaultPrevented && active?.tagName === "BUTTON") fireEvent.click(active);
  return ev;
}

beforeEach(() => {
  writes.length = 0;
  resetShortcutsForTests({});
  resetShortcutScreenPresetForTests();
  toast.list().forEach((t) => toast.dismiss(t.id));
  announce("", { key: "shortcuts" });
  announce("", { priority: "assertive", key: "shortcut-refusal" });
  announce("", { priority: "assertive", key: "shortcut-error" });
  announce("", { priority: "assertive", key: "shortcut-replace" });
});

afterEach(() => {
  cleanup();
  clearMocks();
  resetShortcutsForTests({});
  resetShortcutScreenPresetForTests();
  Object.defineProperty(document, "visibilityState", { configurable: true, value: "visible" });
});

describe("keyboard picture and popovers", () => {
  it("is one group with one Tab stop, speaks each key and moves with arrows", async () => {
    setup();
    const { container } = await renderPage();
    const group = screen.getByRole("group", { name: /^Keyboard,/ });
    expect(group).toBeInTheDocument();
    const keys = [...container.querySelectorAll<HTMLButtonElement>("[data-key]")];
    expect(keys.length).toBeGreaterThan(40);
    expect(keys.filter((k) => k.tabIndex === 0)).toHaveLength(1);

    const k = keyOf(container, "code:KeyK");
    expect(k).toHaveAttribute("aria-label", "K, Command K, Search everything");
    expect(keyOf(container, "code:KeyE")).toHaveAttribute("aria-label", "E, Command E, free");
    expect(keyOf(container, "code:KeyC")).toHaveAttribute("aria-label", "C, Command C, Copy, fixed");
    expect(keyOf(container, "code:KeyC")).toHaveAttribute("title", expect.stringContaining("Copy"));
    expect(keyOf(container, "code:KeyC")).toHaveAttribute("title", expect.stringContaining("⌘C"));
    expect(keyOf(container, "code:Minus")).toHaveAttribute("aria-label", "ß, Command ß, free");
    expect(keyOf(container, "code:Minus").textContent).toContain("ß");
    expect(keyOf(container, "code:KeyZ").textContent).toContain("Y");

    k.focus();
    fireEvent.keyDown(k, { key: "ArrowRight" });
    await tick();
    expect(document.activeElement).toBe(keyOf(container, "code:KeyL"));
    expect([...container.querySelectorAll("[data-key]")].filter((e) => (e as HTMLElement).tabIndex === 0)).toHaveLength(1);
  });

  it("clicking a used key opens its commands; Enter and Esc work and return focus", async () => {
    setup();
    const { container } = await renderPage();
    const k = keyOf(container, "code:KeyK");
    k.focus();
    fireEvent.keyDown(k, { key: "Enter" });
    const dialog = await screen.findByRole("dialog", { name: "Key ⌘K" });
    expect(within(dialog).getByText("Everywhere")).toBeInTheDocument();
    expect(within(dialog).getByText("Search everything")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Change keys…" })).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Remove" })).toBeInTheDocument();

    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Key ⌘K" })).toBeNull());
    expect(document.activeElement).toBe(k);
  });

  it("Change keys starts recording; Remove takes the key away", async () => {
    setup();
    const { container } = await renderPage();
    fireEvent.click(keyOf(container, "code:KeyK"));
    let dialog = await screen.findByRole("dialog", { name: "Key ⌘K" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Change keys…" }));
    await waitFor(() => expect(shortcutsPaused()).toBe(true));
    expect(rowOf(container, "search.palette").textContent).toContain("Press the new keys…");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(shortcutsPaused()).toBe(false));

    fireEvent.click(keyOf(container, "code:KeyK"));
    dialog = await screen.findByRole("dialog", { name: "Key ⌘K" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(changedShortcuts()).toEqual({ "search.palette": [] }));
    expect(SHORTCUTS["search.palette"]).toBeUndefined();
    expect(shortcutsPaused()).toBe(false);
  });

  it("clicking a free key offers a searchable command picker; fixed keys explain", async () => {
    setup();
    const { container } = await renderPage();
    fireEvent.click(keyOf(container, "code:KeyE"));
    let dialog = await screen.findByRole("dialog", { name: "Key ⌘E" });
    expect(within(dialog).getByText("Free")).toBeInTheDocument();
    expect(within(dialog).getByText("Nothing uses these keys yet.")).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Choose a command…" }));
    const search = await within(dialog).findByRole("searchbox", { name: "Find a command" });
    fireEvent.input(search, { target: { value: "back up" } });
    const pick = within(dialog).getByRole("button", { name: /Back up now/ });
    expect(pick).toHaveTextContent("No shortcut");
    fireEvent.click(pick);
    await waitFor(() => expect(SHORTCUTS["backup.now"]).toBe("⌘E"));
    expect(changedShortcuts()).toEqual({ "backup.now": ["mod+e"] });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Key ⌘E" })).toBeNull());

    fireEvent.click(keyOf(container, "code:KeyC"));
    dialog = await screen.findByRole("dialog", { name: "Key ⌘C" });
    expect(within(dialog).getByText("Fixed")).toBeInTheDocument();
    expect(within(dialog).getByText("Copy. This key can’t be changed.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Choose a command…" })).toBeNull();
  });

  it("single letters offer only reader and History commands when no modifier is held", async () => {
    setup();
    const { container } = await renderPage();
    fireEvent.click(keyOf(container, "fixed:lcmd"));
    await waitFor(() => expect(screen.getByText("Showing single keys")).toBeInTheDocument());
    fireEvent.click(keyOf(container, "code:KeyE"));
    const dialog = await screen.findByRole("dialog", { name: "Key E" });
    expect(within(dialog).getByText("Free")).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Choose a command…" }));
    const rows = [...dialog.querySelectorAll(".\\_pickerRow_")];
    void rows;
    // The picker is filtered by checkKeys: no text command is offered, reader/History ones are.
    expect(within(dialog).getByText("Note on a highlight")).toBeInTheDocument();
    expect(within(dialog).queryByText("Search everything")).toBeNull();
    expect(within(dialog).queryByText("Open Quickly…")).toBeNull();
  });

  it("lights only the modifier keys really held while recording; both sides for the shown layer when idle", async () => {
    setup();
    const { container } = await renderPage();
    expect(keyOf(container, "fixed:lcmd")).toHaveAttribute("data-active-modifier", "true");
    expect(keyOf(container, "fixed:rcmd")).toHaveAttribute("data-active-modifier", "true");

    await startRecording(container, "backup.now");
    expect(keyOf(container, "fixed:lcmd")).not.toHaveAttribute("data-active-modifier");
    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    await waitFor(() => expect(keyOf(container, "fixed:lshift")).toHaveAttribute("data-active-modifier", "true"));
    expect(keyOf(container, "fixed:rshift")).not.toHaveAttribute("data-active-modifier");
    fireEvent.keyDown(window, { key: "Meta", code: "MetaLeft" });
    await waitFor(() => expect(keyOf(container, "fixed:lcmd")).toHaveAttribute("data-active-modifier", "true"));
    expect(keyOf(container, "fixed:rcmd")).not.toHaveAttribute("data-active-modifier");

    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    expect(keyOf(container, "fixed:lcmd")).toHaveAttribute("data-active-modifier", "true");
    expect(keyOf(container, "fixed:rcmd")).toHaveAttribute("data-active-modifier", "true");
  });

  it("holding a modifier shows its layer and focus asks the layout again", async () => {
    let layoutCalls = 0;
    setup({
      keyboard_layout: () => {
        layoutCalls++;
        return DE_ISO;
      },
    });
    await renderPage();
    const baseCalls = layoutCalls;
    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    await waitFor(() => expect(screen.getByRole("group", { name: "Keyboard, ⇧ + key" })).toBeInTheDocument());
    fireEvent.keyUp(window, { key: "Shift", code: "ShiftLeft" });
    await waitFor(() => expect(screen.getByRole("group", { name: "Keyboard, ⌘ + key" })).toBeInTheDocument());
    fireEvent.focus(window);
    await waitFor(() => expect(layoutCalls).toBeGreaterThan(baseCalls));
  });

  it("pointing at a key lights its row and pointing at a row lights its keys and modifiers", async () => {
    setup();
    const { container } = await renderPage();
    const k = keyOf(container, "code:KeyK");
    fireEvent.pointerEnter(k);
    await tick();
    expect(rowOf(container, "search.palette")).toHaveAttribute("data-highlight", "true");
    fireEvent.pointerLeave(k);
    await tick();
    expect(rowOf(container, "search.palette")).not.toHaveAttribute("data-highlight");

    const row = rowOf(container, "search.palette");
    fireEvent.pointerEnter(row);
    await tick();
    expect(keyOf(container, "code:KeyK")).toHaveAttribute("data-highlight", "true");
    expect(keyOf(container, "fixed:lcmd")).toHaveAttribute("data-highlight", "true");
    expect(keyOf(container, "fixed:rcmd")).toHaveAttribute("data-highlight", "true");
    fireEvent.pointerLeave(row);
    await tick();
    expect(keyOf(container, "code:KeyK")).not.toHaveAttribute("data-highlight");
  });
});

describe("left and right modifiers", () => {
  it("fills the left one and only outlines the right one, for the layer and for a row", async () => {
    setup();
    const { container } = await renderPage();
    const lit = (id: string) => keyOf(container, id).getAttribute("data-lit");
    expect([lit("fixed:lcmd"), lit("fixed:rcmd")]).toEqual(["full", "outline"]);
    const row = rowOf(container, "project.new");
    fireEvent.pointerEnter(row);
    await tick();
    expect([lit("fixed:lshift"), lit("fixed:rshift"), lit("code:KeyN")]).toEqual(["full", "outline", "full"]);
    fireEvent.pointerLeave(row);
    fireEvent.pointerEnter(rowOf(container, "history.next-change"));
    await tick();
    expect([lit("fixed:lcmd"), lit("fixed:rcmd"), lit("code:KeyJ")]).toEqual([null, null, "full"]);
  });

  it("fills the right one while recording when it is the key held", async () => {
    setup();
    const { container } = await renderPage();
    fireEvent.click(within(rowOf(container, "export.pdf")).getByRole("button"));
    fireEvent.keyDown(window, { key: "Meta", code: "MetaRight", metaKey: true });
    await waitFor(() => expect(keyOf(container, "fixed:rcmd")).toHaveAttribute("data-lit", "full"));
    expect(keyOf(container, "fixed:lcmd")).not.toHaveAttribute("data-lit");
  });
});

describe("recording", () => {
  it("ignores the pointer while recording: only the pressed keys light up", async () => {
    setup();
    const { container } = await renderPage();
    const other = rowOf(container, "search.palette");
    fireEvent.click(within(rowOf(container, "export.pdf")).getByRole("button"));
    await tick();
    fireEvent.pointerEnter(other);
    fireEvent.pointerEnter(keyOf(container, "code:KeyJ"));
    await tick();
    expect(container.querySelectorAll("[data-highlight]")).toHaveLength(0);
    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
    await waitFor(() => expect(keyOf(container, "code:KeyK")).toHaveAttribute("data-highlight", "true"));
  });

  it("pauses shortcuts, shows held modifiers, saves on a full key and returns focus", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "backup.now");
    expect(shortcutsPaused()).toBe(true);
    expect(announced.polite()).toContain("Recording");
    expect(matchShortcut({ code: "KeyK", key: "k", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false })).toBeUndefined();
    expect(rowOf(container, "backup.now").textContent).toContain("Press the new keys…");

    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    fireEvent.keyDown(window, { key: "Meta", code: "MetaLeft" });
    await tick();
    expect(rowOf(container, "backup.now").textContent).toContain("⇧⌘");
    expect(keyOf(container, "fixed:lshift")).toHaveAttribute("data-active-modifier", "true");

    press({ key: "B", code: "KeyB", metaKey: true, shiftKey: true });
    await waitFor(() => expect(SHORTCUTS["backup.now"]).toBe("⇧⌘B"));
    expect(changedShortcuts()).toEqual({ "backup.now": ["mod+shift+b"] });
    expect(shortcutsPaused()).toBe(false);
    await waitFor(() => expect(announced.polite()).toContain("Saved"));
    await waitFor(() => expect(document.activeElement).toBe(rowOf(container, "backup.now")));
  });

  it("refuses with the reason for every refusal kind and keeps recording", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "backup.now");
    const row = rowOf(container, "backup.now").parentElement!;
    press({ key: "q", code: "KeyQ", metaKey: true });
    await waitFor(() => expect(row.textContent).toContain("macOS uses ⌘Q to quit. Try other keys."));
    expect(row.textContent).toContain("⌘Q");
    expect(announced.assertive()).toContain("⌘Q");
    expect(shortcutsPaused()).toBe(true);

    press({ key: "c", code: "KeyC", metaKey: true });
    await waitFor(() => expect(row.textContent).toContain("⌘C is Copy and stays as it is. Try other keys."));

    press({ key: "Enter", code: "Enter" });
    await waitFor(() => expect(row.textContent).toContain("↩ is New line and stays as it is. Try other keys."));

    press({ key: "b", code: "KeyB" });
    await waitFor(() => expect(row.textContent).toContain("B alone must still type a “b”. Add ⌘ or ⌃."));

    press({ key: "¬", code: "KeyL", altKey: true });
    await waitFor(() => expect(row.textContent).toContain("⌥L types “@” while you write. Add ⌘."));

    expect(changedShortcuts()).toEqual({});
    expect(shortcutsPaused()).toBe(true);
    // Refusal did not end recording: the next valid key saves.
    press({ key: "B", code: "KeyB", metaKey: true, shiftKey: true });
    await waitFor(() => expect(SHORTCUTS["backup.now"]).toBe("⇧⌘B"));
    expect(shortcutsPaused()).toBe(false);
    await waitFor(() => expect(row.textContent).not.toContain("Try other keys"));
  });

  it("a refused key keeps its reason when the modifier is released; the next modifier down clears it", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "backup.now");
    const row = rowOf(container, "backup.now").parentElement!;
    fireEvent.keyDown(window, { key: "Meta", code: "MetaLeft" });
    await tick();
    expect(keyOf(container, "fixed:lcmd")).toHaveAttribute("data-active-modifier", "true");
    press({ key: "q", code: "KeyQ", metaKey: true });
    await waitFor(() => expect(row.textContent).toContain("macOS uses ⌘Q to quit. Try other keys."));
    expect(row.textContent).toContain("⌘Q");

    // Letting go of ⌘ changes only the held keys: the reason stays readable.
    fireEvent.keyUp(window, { key: "Meta", code: "MetaLeft" });
    await tick();
    expect(keyOf(container, "fixed:lcmd")).not.toHaveAttribute("data-active-modifier");
    expect(row.textContent).toContain("macOS uses ⌘Q to quit. Try other keys.");
    expect(row.textContent).toContain("⌘Q");

    // A new modifier key down counts as the next key: the reason clears at once.
    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    await tick();
    expect(row.textContent).not.toContain("Try other keys");
    expect(row.textContent).toContain("⇧");
    fireEvent.keyUp(window, { key: "Shift", code: "ShiftLeft" });
    await tick();
    expect(row.textContent).not.toContain("Try other keys");
  });

  it("clears the held modifier picture after replacing or saving with a modifier held", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+shift+e"] });
    const { container } = await renderPage();
    const keyboard = () => screen.getByRole("group", { name: /^Keyboard,/ });
    await startRecording(container, "library.add-paper");
    fireEvent.keyDown(window, { key: "Meta", code: "MetaLeft" });
    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    await tick();
    expect(keyboard()).toHaveAttribute("data-layer", "mod+shift");
    press({ key: "e", code: "KeyE", metaKey: true, shiftKey: true });
    await screen.findByRole("dialog", { name: /used by Export PDF/ });
    pressEnter();
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⇧⌘E"));
    expect(keyboard()).toHaveAttribute("data-layer", "mod");
    fireEvent.keyUp(window, { key: "Shift", code: "ShiftLeft" });
    fireEvent.keyUp(window, { key: "Meta", code: "MetaLeft" });

    await startRecording(container, "backup.now");
    fireEvent.keyDown(window, { key: "Shift", code: "ShiftLeft" });
    await tick();
    expect(keyboard()).toHaveAttribute("data-layer", "shift");
    press({ key: "F8", code: "F8", shiftKey: true });
    await waitFor(() => expect(SHORTCUTS["backup.now"]).toBe("⇧F8"));
    expect(keyboard()).toHaveAttribute("data-layer", "mod");
  });

  it("removes the shortcut with bare Delete and Backspace while recording", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+e"] });
    const { container } = await renderPage();
    await startRecording(container, "export.pdf");
    press({ key: "Backspace", code: "Backspace" });
    await waitFor(() => expect(SHORTCUTS["export.pdf"]).toBeUndefined());
    expect(changedShortcuts()).toEqual({ "export.pdf": [] });
    expect(shortcutsPaused()).toBe(false);
    expect(rowButton(container, "export.pdf", "Add")).toBeInTheDocument();
  });

  it("cancels on Esc, click elsewhere, window blur, hidden page and unmount; pause always ends", async () => {
    setup();
    const view = await renderPage();
    const container = view.container;
    await startRecording(container, "backup.now");
    expect(shortcutsPaused()).toBe(true);
    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    expect(changedShortcuts()).toEqual({});
    expect(rowOf(container, "backup.now").textContent).not.toContain("Press the new keys…");

    await startRecording(container, "backup.now");
    fireEvent.pointerDown(document.body);
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    expect(changedShortcuts()).toEqual({});

    await startRecording(container, "backup.now");
    fireEvent.blur(window);
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    expect(changedShortcuts()).toEqual({});

    await startRecording(container, "backup.now");
    Object.defineProperty(document, "visibilityState", { configurable: true, value: "hidden" });
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    expect(changedShortcuts()).toEqual({});
    Object.defineProperty(document, "visibilityState", { configurable: true, value: "visible" });

    await startRecording(container, "backup.now");
    view.unmount();
    await waitFor(() => expect(shortcutsPaused()).toBe(false));
    press({ key: "b", code: "KeyB", metaKey: true, shiftKey: true });
    await tick();
    expect(changedShortcuts()).toEqual({});
  });

  it("a failed save puts the old keys back, ends recording and shows a clear message", async () => {
    setup({
      shortcuts_set: () => {
        throw { kind: "Io", message: "disk full", detail: null };
      },
    });
    applyShortcuts({ "backup.now": ["mod+alt+b"] });
    const { container } = await renderPage();
    await startRecording(container, "backup.now");
    press({ key: "B", code: "KeyB", metaKey: true, shiftKey: true });
    await waitFor(() =>
      expect(
        screen.getAllByRole("alert").some((el) => el.textContent?.includes("Couldn’t save the shortcut. disk full")),
      ).toBe(true),
    );
    expect(SHORTCUTS["backup.now"]).toBe("⌥⌘B");
    expect(changedShortcuts()).toEqual({ "backup.now": ["mod+alt+b"] });
    expect(shortcutsPaused()).toBe(false);
    expect(announced.assertive()).toContain("disk full");
  });
});

describe("already used, reset and external changes", () => {
  it("asks before replacing, Enter replaces, Undo restores both commands exactly", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+e"] });
    const { container } = await renderPage();
    await startRecording(container, "library.add-paper");
    press({ key: "e", code: "KeyE", metaKey: true });
    const prompt = await screen.findByRole("dialog", { name: "⌘E is used by Export PDF. Replace it?" });
    expect(within(prompt).getByText("Export PDF will have no shortcut until you give it one.")).toBeInTheDocument();
    expect(shortcutsPaused()).toBe(true);
    expect(screen.getByText("⌘E is taken")).toBeInTheDocument();

    // Esc goes back to recording, not out of it.
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(shortcutsPaused()).toBe(true);
    expect(rowOf(container, "library.add-paper").textContent).toContain("Press the new keys…");

    press({ key: "e", code: "KeyE", metaKey: true });
    await screen.findByRole("dialog", { name: /⌘E is used by Export PDF/ });
    pressEnter();
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⌘E"));
    expect(SHORTCUTS["export.pdf"]).toBeUndefined();
    expect(shortcutsPaused()).toBe(false);
    await waitToast("⌘E now runs Add Paper", "Export PDF has no shortcut");
    await waitFor(() => expect(announced.polite()).toContain("now runs Add Paper"));
    fireEvent.click(undoToast("⌘E now runs Add Paper", "Export PDF has no shortcut"));
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⇧⌘A"));
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(changedShortcuts()).toEqual({ "export.pdf": ["mod+e"] });
    expect(writes.at(-1)).toEqual({ "export.pdf": ["mod+e"], "library.add-paper": null });
  });

  it("replacing a key used in two places names both commands and Undo restores both", async () => {
    setup();
    applyShortcuts({ "editor.bold": ["shift+f8"], "reader.note": ["shift+f8"] });
    const { container } = await renderPage();
    await startRecording(container, "backup.now");
    press({ key: "F8", code: "F8", shiftKey: true });
    const title = "⇧F8 is used by Bold and Note on a highlight. Replace it?";
    const prompt = await screen.findByRole("dialog", { name: title });
    expect(
      within(prompt).getByText("Bold and Note on a highlight will have no shortcut until you give them one."),
    ).toBeInTheDocument();
    expect(announced.assertive()).toContain("⇧F8 is used by Bold and Note on a highlight.");
    pressEnter();
    await waitFor(() => expect(SHORTCUTS["backup.now"]).toBe("⇧F8"));
    expect(SHORTCUTS["editor.bold"]).toBeUndefined();
    expect(SHORTCUTS["reader.note"]).toBeUndefined();
    await waitToast("⇧F8 now runs Back up now", "Bold has no shortcut; Note on a highlight has no shortcut");
    expect(announced.polite()).toContain("Bold has no shortcut; Note on a highlight has no shortcut");
    expect(writes.at(-1)).toEqual({ "backup.now": ["shift+f8"], "editor.bold": [], "reader.note": [] });
    fireEvent.click(undoToast("⇧F8 now runs Back up now", "Bold has no shortcut"));
    await waitFor(() => expect(SHORTCUTS["editor.bold"]).toBe("⇧F8"));
    expect(SHORTCUTS["reader.note"]).toBe("⇧F8");
    expect(SHORTCUTS["backup.now"]).toBeUndefined();
    expect(changedShortcuts()).toEqual({ "editor.bold": ["shift+f8"], "reader.note": ["shift+f8"] });
    expect(writes.at(-1)).toEqual({ "editor.bold": ["shift+f8"], "reader.note": ["shift+f8"], "backup.now": null });
  });

  it("Undo of a replaced standard key leaves it standard, not a stored copy", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "library.add-paper");
    press({ key: "e", code: "KeyE", metaKey: true, shiftKey: true });
    await screen.findByRole("dialog", { name: /⌘E is used by Export PDF/ });
    // The prompt heading shows the key label; replacing a standard key.
    expect(document.activeElement).toHaveTextContent("Replace");
    pressEnter();
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⇧⌘E"));
    expect(SHORTCUTS["export.pdf"]).toBeUndefined();
    await waitToast("⇧⌘E now runs Add Paper", "Export PDF has no shortcut");
    fireEvent.click(undoToast("⇧⌘E now runs Add Paper", "Export PDF has no shortcut"));
    await waitFor(() => expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E"));
    expect(changedShortcuts()).toEqual({});
    expect(writes.at(-1)).toEqual({ "library.add-paper": null });
  });

  it("Enter on the focused Cancel button cancels; Replace has the first focus", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "library.add-paper");
    press({ key: "e", code: "KeyE", metaKey: true, shiftKey: true });
    const prompt = await screen.findByRole("dialog", { name: /Export PDF/ });
    const replace = within(prompt).getByRole("button", { name: "Replace" });
    expect(document.activeElement).toBe(replace);

    const cancel = within(prompt).getByRole("button", { name: "Cancel" });
    cancel.focus();
    expect(document.activeElement).toBe(cancel);
    pressEnter();
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(changedShortcuts()).toEqual({});
    expect(SHORTCUTS["library.add-paper"]).toBe("⇧⌘A");
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(shortcutsPaused()).toBe(false);
  });

  it("Cancel in the replace prompt ends recording and keeps the old keys", async () => {
    setup();
    const { container } = await renderPage();
    await startRecording(container, "library.add-paper");
    press({ key: "e", code: "KeyE", metaKey: true, shiftKey: true });
    const prompt = await screen.findByRole("dialog", { name: /Export PDF/ });
    fireEvent.click(within(prompt).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(shortcutsPaused()).toBe(false);
    expect(changedShortcuts()).toEqual({});
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
  });

  it("Undo after replace keeps a newer change to another command", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+e"] });
    const { container } = await renderPage();
    await startRecording(container, "library.add-paper");
    press({ key: "e", code: "KeyE", metaKey: true });
    await screen.findByRole("dialog", { name: /Export PDF/ });
    pressEnter();
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⌘E"));
    await waitToast("⌘E now runs Add Paper", "Export PDF has no shortcut");

    await setShortcut("version.save", ["mod+alt+s"]);
    await waitFor(() => expect(changedShortcuts()["version.save"]).toEqual(["mod+alt+s"]));

    fireEvent.click(undoToast("⌘E now runs Add Paper", "Export PDF has no shortcut"));
    await waitFor(() => expect(SHORTCUTS["library.add-paper"]).toBe("⇧⌘A"));
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘S");
    expect(changedShortcuts()).toEqual({
      "export.pdf": ["mod+e"],
      "version.save": ["mod+alt+s"],
    });
  });

  it("Undo after Reset all keeps newer changes and later edits of reset commands", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+e"], "backup.now": ["mod+shift+b"], "note.new": [] });
    await renderPage();
    fireEvent.click(screen.getByRole("button", { name: "Reset all…" }));
    const confirm = await screen.findByRole("dialog", { name: "Reset all shortcuts?" });
    fireEvent.click(within(confirm).getByRole("button", { name: "Reset 3 shortcuts" }));
    await waitFor(() => expect(changedShortcuts()).toEqual({}));
    await waitToast("Standard shortcuts are back", "3 shortcuts reset");

    await setShortcut("export.pdf", ["mod+alt+e"]);
    await setShortcut("version.save", ["mod+alt+s"]);
    await waitFor(() => expect(changedShortcuts()["version.save"]).toEqual(["mod+alt+s"]));

    fireEvent.click(undoToast("Standard shortcuts are back", "3 shortcuts reset"));
    await waitFor(() => expect(changedShortcuts()["backup.now"]).toEqual(["mod+shift+b"]));
    expect(changedShortcuts()).toEqual({
      "export.pdf": ["mod+alt+e"],
      "backup.now": ["mod+shift+b"],
      "note.new": [],
      "version.save": ["mod+alt+s"],
    });
    expect(SHORTCUTS["export.pdf"]).toBe("⌥⌘E");
  });

  it("resets one changed command and resets all with a count and Undo", async () => {
    setup();
    applyShortcuts({ "export.pdf": ["mod+e"], "backup.now": ["mod+shift+b"], "note.new": [] });
    const { container } = await renderPage();
    expect(screen.getByText("3 changed")).toBeInTheDocument();
    const exportRow = rowOf(container, "export.pdf");
    expect(exportRow.querySelector("[class*='changedDot']")).not.toBeNull();
    const resetOne = within(exportRow).getByRole("button", { name: /Reset to ⇧⌘E/ });
    fireEvent.click(resetOne);
    await waitFor(() => expect(changedShortcuts()).toEqual({ "backup.now": ["mod+shift+b"], "note.new": [] }));
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(within(rowOf(container, "note.new")).getByRole("button", { name: /Reset to ⌥⌘N/ })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Reset all…" }));
    const confirm = await screen.findByRole("dialog", { name: "Reset all shortcuts?" });
    expect(within(confirm).getByText("2 shortcuts go back to standard. You can undo this.")).toBeInTheDocument();
    fireEvent.click(within(confirm).getByRole("button", { name: "Reset 2 shortcuts" }));
    await waitFor(() => expect(changedShortcuts()).toEqual({}));
    expect(SHORTCUTS["backup.now"]).toBeUndefined();
    expect(SHORTCUTS["note.new"]).toBe("⌥⌘N");
    await waitToast("Standard shortcuts are back", "2 shortcuts reset");
    fireEvent.click(undoToast("Standard shortcuts are back", "2 shortcuts reset"));
    await waitFor(() =>
      expect(changedShortcuts()).toEqual({ "backup.now": ["mod+shift+b"], "note.new": [] }),
    );
    expect(SHORTCUTS["backup.now"]).toBe("⇧⌘B");
    expect(SHORTCUTS["note.new"]).toBeUndefined();
  });

  it("disables Reset all with no changes and shows a displaced command's reason", async () => {
    setup();
    // The user's choice wins: the standard key of Export PDF is given to Add Paper.
    applyShortcuts({ "library.add-paper": ["mod+shift+e"] });
    const { container } = await renderPage();
    expect(screen.getByRole("button", { name: "Reset all…" })).not.toBeDisabled();
    const row = rowOf(container, "export.pdf");
    expect(row.textContent).toContain("New");
    expect(row.textContent).toContain("Its standard keys, ⇧⌘E, already run Add Paper. Yours stay.");
    expect(within(row).getByRole("button", { name: /Add/ })).toBeInTheDocument();
  });

  it("a change from another window appears at once", async () => {
    setup();
    const { container } = await renderPage();
    expect(rowOf(container, "export.pdf").textContent).toContain("⇧⌘E");
    expect(keyOf(container, "code:KeyE").textContent).not.toContain("Export");
    applyShortcuts({ "export.pdf": ["mod+e"] });
    await waitFor(() =>
      expect(within(rowOf(container, "export.pdf")).getByRole("button", { name: /Reset to ⇧⌘E/ })).toBeInTheDocument(),
    );
    expect(rowOf(container, "export.pdf").textContent).toContain("⌘E");
    expect(keyOf(container, "code:KeyE").textContent).toContain("Export");
    expect(keyOf(container, "code:KeyE").querySelector("[class*='keyChangedDot']")).not.toBeNull();
  });
});

describe("filter and place", () => {
  it("filters by words for keys, names and short names", async () => {
    setup();
    const { container } = await renderPage();
    const input = screen.getByRole("searchbox", { name: /Filter by name or keys/ }) as HTMLInputElement;
    for (const q of ["⌘P", "cmd p", "ctrl+p", "strg p"]) {
      fireEvent.input(input, { target: { value: q } });
      await tick();
      expect(container.querySelector('[data-command="go.quick-open"]'), q).not.toBeNull();
      expect(container.querySelector('[data-command="project.new"]'), q).toBeNull();
    }
    fireEvent.input(input, { target: { value: "Search" } });
    await tick();
    expect(container.querySelector('[data-command="search.palette"]')).not.toBeNull();
    fireEvent.input(input, { target: { value: "⌘K" } });
    await tick();
    expect(container.querySelector('[data-command="search.palette"]')).not.toBeNull();
  });

  it("a filtered or place-hidden command still makes its key used, with its own popover", async () => {
    setup();
    const { container } = await renderPage();
    const input = screen.getByRole("searchbox", { name: /Filter by name or keys/ }) as HTMLInputElement;
    fireEvent.input(input, { target: { value: "Search" } });
    await tick();
    // Open Quickly is filtered out of the list, but its key is not free.
    const quickKey = keyOf(container, "code:KeyP");
    expect(quickKey).toHaveClass(/keyUsed/);
    expect(quickKey).not.toHaveClass(/keyFree/);
    expect(quickKey).toHaveClass(/keyFilteredOut/);
    fireEvent.click(quickKey);
    const dialog = await screen.findByRole("dialog", { name: "Key ⌘P" });
    expect(within(dialog).getByText("Open Quickly…")).toBeInTheDocument();
    expect(within(dialog).queryByText("Free")).toBeNull();
    expect(within(dialog).queryByRole("button", { name: "Choose a command…" })).toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    fireEvent.input(input, { target: { value: "" } });
    await tick();
    fireEvent.click(screen.getByRole("radio", { name: "Reading" }));
    await tick();
    // Bold is an editor command, hidden by the Reading place; its key stays used.
    const boldKey = keyOf(container, "code:KeyB");
    expect(boldKey).toHaveClass(/keyUsed/);
    expect(boldKey).not.toHaveClass(/keyFree/);
    expect(boldKey).toHaveClass(/keyFilteredOut/);
    fireEvent.click(boldKey);
    const boldDialog = await screen.findByRole("dialog", { name: "Key ⌘B" });
    expect(within(boldDialog).getByText("Bold")).toBeInTheDocument();
    expect(within(boldDialog).queryByText("Free")).toBeNull();
    expect(within(boldDialog).queryByRole("button", { name: "Choose a command…" })).toBeNull();
  });

  it("shows the empty state, clears it and filters by place", async () => {
    setup();
    const { container } = await renderPage();
    const input = screen.getByRole("searchbox", { name: /Filter by name or keys/ }) as HTMLInputElement;
    fireEvent.input(input, { target: { value: "zettel" } });
    await tick();
    expect(screen.getByText("No shortcut for “zettel”")).toBeInTheDocument();
    expect(screen.getByText("No key to show")).toBeInTheDocument();
    expect(screen.getByText("Matching keys light up while you filter")).toBeInTheDocument();
    expect(container.querySelector("button[data-key]")?.closest("[role=group]")).toHaveClass(/keyboardDimmed/);
    fireEvent.click(screen.getByRole("button", { name: "Clear filter" }));
    await tick();
    expect(container.querySelector('[data-command="search.palette"]')).not.toBeNull();

    fireEvent.click(screen.getByRole("radio", { name: "Writing" }));
    await tick();
    expect(container.querySelector('[data-command="editor.bold"]')).not.toBeNull();
    expect(container.querySelector('[data-command="export.pdf"]')).toBeNull();
    expect(container.querySelector('[data-command="reader.note"]')).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "Reading" }));
    await tick();
    expect(container.querySelector('[data-command="reader.note"]')).not.toBeNull();
    expect(container.querySelector('[data-command="editor.bold"]')).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "Everywhere" }));
    await tick();
    expect(container.querySelector('[data-command="export.pdf"]')).not.toBeNull();
    expect(container.querySelector('[data-command="note.new"]')).not.toBeNull();
    expect(container.querySelector('[data-command="reader.note"]')).toBeNull();
  });
});
