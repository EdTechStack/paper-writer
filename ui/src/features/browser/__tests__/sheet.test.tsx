import { fireEvent, render, screen, waitFor, cleanup } from "@solidjs/testing-library";
import { setReducedMotionOverride } from "~/design/motion";
import { events } from "~/ipc/client";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import { SetupSheetHost } from "../SetupSheet";
import { applyConnections, openSheet, resetBrowserStoreForTests, sheet } from "../store";
import { bootstrapFixture, connection, connections, NOW } from "./fixtures";

function setup(list = connections([connection("chrome", { state: "waiting" }), connection("edge"), connection("search")]), extra: Handlers = {}) {
  const calls: Array<{ cmd: string; args: Record<string, unknown> }> = [];
  const track = (cmd: string, fn: (a: Record<string, unknown>) => unknown) => (a: Record<string, unknown>) => {
    calls.push({ cmd, args: a });
    return fn(a);
  };
  mockCommands({
    browser_connections: () => list,
    browser_copy_address: track("browser_copy_address", () => null),
    browser_show_folder: track("browser_show_folder", () => null),
    browser_try: track("browser_try", () => null),
    ...(Object.fromEntries(
      Object.entries(extra).map(([k, fn]) => [
        k,
        (a: Record<string, unknown>) => {
          calls.push({ cmd: k, args: a });
          return (fn as (a: Record<string, unknown>) => unknown)(a);
        },
      ]),
    ) as Handlers),
  });
  return calls;
}

beforeAll(() => setReducedMotionOverride(true));
afterAll(() => setReducedMotionOverride(null));
beforeEach(() => setBootstrapForTests(bootstrapFixture({ frozen_now: NOW })));
afterEach(() => {
  cleanup();
  clearMocks();
  resetBrowserStoreForTests();
  setBootstrapForTests(null);
});

describe("21D Set up Chrome", () => {
  it("shows the three drawn steps, the address chip, privacy line and waiting footer", async () => {
    setup();
    render(() => <SetupSheetHost />);
    openSheet("chrome");
    expect(await screen.findByRole("heading", { name: "Set up Chrome" })).toBeInTheDocument();
    expect(screen.getByText("Three steps, about a minute.")).toBeInTheDocument();
    expect(screen.getByText("Open the extensions page")).toBeInTheDocument();
    expect(screen.getAllByText("chrome://extensions").length).toBeGreaterThan(0);
    expect(screen.getByText("Switch on Developer mode")).toBeInTheDocument();
    expect(screen.getByText("Drag this folder onto the page")).toBeInTheDocument();
    expect(screen.getByText("Paper Writer for Chrome")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy address" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Show in Finder" })).toBeInTheDocument();
    expect(
      screen.getByText("It reads the page only while the panel is open, and hands papers only to Paper Writer on this Mac."),
    ).toBeInTheDocument();
    expect(screen.getByText("Waiting for Chrome…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Finish later" })).toBeInTheDocument();
  });

  it("copies the address and reveals the folder; command errors stay in the sheet", async () => {
    const calls = setup(undefined, {
      browser_show_folder: () => {
        throw { kind: "NotFound", message: "Connect Chrome first", detail: null };
      },
    });
    render(() => <SetupSheetHost />);
    openSheet("chrome");
    fireEvent.click(await screen.findByRole("button", { name: "Copy address" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_copy_address")?.args.browser).toBe("chrome"));
    expect(await screen.findByRole("button", { name: "Copied" })).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole("button", { name: "Show in Finder" })[0]!);
    expect(await screen.findByRole("alert")).toHaveTextContent("Connect Chrome first");
  });

  it("turns to connected by itself through BrowserChanged, and Try it calls browser_try", async () => {
    const calls = setup();
    render(() => <SetupSheetHost />);
    openSheet("chrome");
    await screen.findByRole("heading", { name: "Set up Chrome" });
    await events.browserChanged.emit(
      connections([
        connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" }),
        connection("edge"),
        connection("search"),
      ]),
    );
    expect(await screen.findByText("Chrome is connected")).toBeInTheDocument();
    expect(screen.getByText("Open any paper and click the Paper Writer icon.")).toBeInTheDocument();
    expect(screen.getByText("Pin the icon: click the puzzle piece next to the address bar, then the pin.")).toBeInTheDocument();
    expect(screen.getByText("Attention Is All You Need, on arXiv")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try it with this paper" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_try")?.args.browser).toBe("chrome"));
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(sheet()).toBeNull());
  });

  it("after a minute the help list replaces the footer line and the sheet keeps waiting", async () => {
    vi.useFakeTimers();
    try {
      setup();
      applyConnections(connections([connection("chrome", { state: "waiting" })]));
      render(() => <SetupSheetHost />);
      openSheet("chrome");
      expect(await screen.findByText("Waiting for Chrome…")).toBeInTheDocument();
      expect(screen.queryByText("Still waiting for Chrome. Check these:")).toBeNull();
      vi.advanceTimersByTime(60_000);
      expect(await screen.findByText("Still waiting for Chrome. Check these:")).toBeInTheDocument();
      expect(screen.getByText("Developer mode is switched on.")).toBeInTheDocument();
      expect(screen.getByText(/You dragged the whole folder/)).toBeInTheDocument();
      expect(screen.queryByText("Waiting for Chrome…")).toBeNull();
      expect(sheet()).not.toBeNull();
      expect(screen.getByRole("button", { name: "Finish later" })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });


  it("closes with Escape", async () => {
    setup();
    render(() => <SetupSheetHost />);
    openSheet("chrome");
    await screen.findByRole("heading", { name: "Set up Chrome" });
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(sheet()).toBeNull());
  });

  it("shows the help list immediately on the 21D.waiting deep link", async () => {
    setup();
    render(() => <SetupSheetHost />);
    openSheet("chrome", null, { waitHelp: true });
    expect(await screen.findByText("Still waiting for Chrome. Check these:")).toBeInTheDocument();
  });

  it("keeps the sheet open after an error from Try it", async () => {
    setup(connections([connection("chrome", { state: "connected", last_seen: NOW })]), {
      browser_try: () => {
        throw { kind: "NotFound", message: "Chrome is not installed", detail: null };
      },
    });
    render(() => <SetupSheetHost />);
    openSheet("chrome");
    fireEvent.click(await screen.findByRole("button", { name: "Try it with this paper" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Chrome is not installed");
    expect(screen.getByText("Chrome is connected")).toBeInTheDocument();
  });
});

describe("21D.edge and 21E", () => {
  it("Edge uses edge://extensions and Developer mode at the left", async () => {
    setup(connections([connection("chrome"), connection("edge", { state: "waiting" })]));
    render(() => <SetupSheetHost />);
    openSheet("edge");
    expect(await screen.findByRole("heading", { name: "Set up Edge" })).toBeInTheDocument();
    expect(screen.getAllByText("edge://extensions").length).toBeGreaterThan(0);
    expect(screen.getByText("At the left, at the bottom.")).toBeInTheDocument();
    expect(screen.getByText("Folder “Paper Writer for Edge”.")).toBeInTheDocument();
    expect(screen.getByText("Waiting for Edge…")).toBeInTheDocument();
  });

  it("Search has its own three steps", async () => {
    setup(connections([connection("chrome"), connection("edge"), connection("search", { state: "waiting" })]));
    render(() => <SetupSheetHost />);
    openSheet("search");
    expect(await screen.findByRole("heading", { name: "Set up Search" })).toBeInTheDocument();
    expect(screen.getByText("Open Search’s settings")).toBeInTheDocument();
    expect(screen.getByText("Click “Load Unpacked”")).toBeInTheDocument();
    expect(screen.getByText("Choose this folder")).toBeInTheDocument();
    expect(screen.getByText("Drag the folder into the window that opened, then click Load Extension.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Copy address" })).toBeNull();
    expect(screen.getAllByText("Paper Writer for Search").length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Show in Finder" })).toBeInTheDocument();
    expect(screen.getByText("Waiting for Search…")).toBeInTheDocument();
  });

  it("Search has its own help after a minute, without Developer mode", async () => {
    setup(connections([connection("search", { state: "waiting" })]));
    render(() => <SetupSheetHost />);
    openSheet("search", null, { waitHelp: true });
    expect(await screen.findByText("Still waiting for Search. Check these:")).toBeInTheDocument();
    expect(screen.getByText(/You chose the whole folder “Paper Writer for Search”/)).toBeInTheDocument();
    expect(screen.queryByText("Developer mode is switched on.")).toBeNull();
  });
});
