import { createSignal, type Setter } from "solid-js";
import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { createSettingsSearch, SPane } from "~/features/settings/SettingsSearch";
import { settings } from "~/shell/slots";
import { resetShortcutsForTests } from "~/shell/shortcuts";
import { ShortcutsPage } from "../ShortcutsPage";
import { resetShortcutScreenPresetForTests, takeShortcutScreenPreset } from "../screenPreset";
import { DE_ISO } from "./testLayouts";

const tick = () => new Promise((r) => setTimeout(r, 0));
let setSearchQuery: Setter<string> = () => {};
let layoutCalls = 0;

function Harness(props: { initial: string }) {
  const [q, setQ] = createSignal(props.initial);
  setSearchQuery = setQ;
  const search = createSettingsSearch(q);
  return (
    <search.Provider>
      <span data-testid="total">{search.total()}</span>
      <SPane id="shortcuts">
        <ShortcutsPage />
      </SPane>
    </search.Provider>
  );
}

beforeEach(() => {
  layoutCalls = 0;
  resetShortcutsForTests({});
  resetShortcutScreenPresetForTests();
  settings.close();
  mockCommands({
    keyboard_layout: () => {
      layoutCalls++;
      return DE_ISO;
    },
  });
});

afterEach(() => {
  cleanup();
  clearMocks();
  settings.close();
  resetShortcutScreenPresetForTests();
});

describe("Settings search rows for Keyboard shortcuts", () => {
  it("finds the page by keyboard, shortcut, keys and hotkey without mounting the editor", async () => {
    render(() => <Harness initial="keyboard" />);
    await tick();
    const open = () => screen.queryByRole("button", { name: "Open Keyboard shortcuts" });
    expect(open()).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: /^Keyboard,/ })).toBeNull();
    expect(layoutCalls).toBe(0);

    for (const q of ["shortcut", "keys", "hotkey"]) {
      setSearchQuery(q);
      await tick();
      expect(open(), q).toBeInTheDocument();
      expect(screen.queryByRole("group", { name: /^Keyboard,/ })).toBeNull();
      expect(layoutCalls).toBe(0);
    }

    setSearchQuery("language");
    await tick();
    expect(open()).toBeNull();
    expect(screen.getByTestId("total")).toHaveTextContent("0");
    expect(layoutCalls).toBe(0);
  });

  it("lists matching command names as plain text (at most 5) with keys and opens the filter", async () => {
    render(() => <Harness initial="zoom" />);
    await tick();
    expect(screen.getByRole("button", { name: "Open Zoom In" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Zoom Out" })).toBeInTheDocument();
    expect(screen.getByText("⌘+")).toBeInTheDocument();
    expect(screen.getByText("⌘−")).toBeInTheDocument();

    setSearchQuery("e");
    await tick();
    const buttons = screen.getAllByRole("button", { name: /^Open / });
    const commands = buttons
      .map((b) => b.getAttribute("aria-label") ?? "")
      .filter((n) => n !== "Open Keyboard shortcuts")
      .map((n) => n.slice("Open ".length));
    expect(commands.length).toBeGreaterThan(0);
    expect(commands.length).toBeLessThanOrEqual(5);
    for (const name of commands) expect(name.toLowerCase()).toContain("e");

    setSearchQuery("zoom");
    await tick();
    fireEvent.click(screen.getByRole("button", { name: "Open Zoom In" }));
    expect(settings.isOpen()).toBe(true);
    expect(takeShortcutScreenPreset()?.query).toBe("Zoom In");
  });
});
