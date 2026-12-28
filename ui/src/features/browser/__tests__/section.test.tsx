import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { setReducedMotionOverride } from "~/design/motion";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import { BrowserSection } from "../BrowserSection";
import { SetupSheetHost } from "../SetupSheet";
import { connections, connection, bootstrapFixture } from "./fixtures";
import { resetBrowserStoreForTests } from "../store";

function setup(handlers: Handlers = {}) {
  const calls: Array<{ cmd: string; args: Record<string, unknown> }> = [];
  mockCommands({
    browser_connections: () => connections([connection("chrome"), connection("edge"), connection("search")]),
    browser_connect: (a) => {
      calls.push({ cmd: "browser_connect", args: a });
      return connection(a.browser as "chrome", { state: "waiting" });
    },
    browser_disconnect: (a) => {
      calls.push({ cmd: "browser_disconnect", args: a });
      return connection(a.browser as "chrome", { state: "not-connected" });
    },
    ...handlers,
  });
  return calls;
}

beforeAll(() => setReducedMotionOverride(true));
afterAll(() => setReducedMotionOverride(null));
beforeEach(() => setBootstrapForTests(bootstrapFixture()));
afterEach(() => {
  clearMocks();
  resetBrowserStoreForTests();
  setBootstrapForTests(null);
});

describe("21C Settings section", () => {
  it("lists installed browsers as not connected with a Connect button", async () => {
    setup();
    render(() => <BrowserSection />);
    expect(await screen.findByText("Google Chrome")).toBeInTheDocument();
    expect(screen.getByText("Microsoft Edge")).toBeInTheDocument();
    expect(screen.getByText("Search")).toBeInTheDocument();
    expect(screen.getAllByText("Not connected")).toHaveLength(3);
    expect(screen.getAllByRole("button", { name: "Connect" })).toHaveLength(3);
    expect(screen.getByText(/with its PDF and BibTeX\./)).toBeInTheDocument();
  });

  it("shows Connected · last used today and the more menu on a connected row", async () => {
    const calls = setup({
      browser_connections: () =>
        connections([
          connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" }),
          connection("edge"),
          connection("search"),
        ]),
    });
    render(() => <BrowserSection />);
    expect(await screen.findByText("Connected · last used today")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "More options for Chrome" }));
    expect(await screen.findByRole("menuitem", { name: "Set up again…" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("menuitem", { name: "Disconnect" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_disconnect")?.args.browser).toBe("chrome"));
    expect(await screen.findByText("Not connected. Also remove Paper Writer on Chrome’s extensions page.")).toBeInTheDocument();
  });

  it("shows the waiting row with Continue setup and opens the sheet without writing again", async () => {
    const calls = setup({
      browser_connections: () => connections([connection("chrome", { state: "waiting" }), connection("edge")]),
    });
    render(() => (
      <>
        <BrowserSection />
        <SetupSheetHost />
      </>
    ));
    expect(await screen.findByText("Waiting for Chrome…")).toBeInTheDocument();
    const btn = screen.getByRole("button", { name: "Continue setup" });
    fireEvent.click(btn);
    expect(await screen.findByRole("heading", { name: "Set up Chrome" })).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "browser_connect")).toBe(false);
  });

  it("shows the silent row in amber and Set up again connects and opens the sheet", async () => {
    const calls = setup({
      browser_connections: () => connections([connection("chrome", { state: "silent", last_seen: "2026-10-19T09:00:00Z" })]),
    });
    render(() => (
      <>
        <BrowserSection />
        <SetupSheetHost />
      </>
    ));
    expect(await screen.findByText("Nothing from Chrome since Monday. Is Developer mode still on?")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Set up again" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_connect")?.args.browser).toBe("chrome"));
    expect(await screen.findByRole("heading", { name: "Set up Chrome" })).toBeInTheDocument();
  });

  it("Connect calls browser_connect and the sheet turns connected through BrowserChanged", async () => {
    const calls = setup();
    render(() => (
      <>
        <BrowserSection />
        <SetupSheetHost />
      </>
    ));
    await screen.findByText("Google Chrome");
    const btn = screen.getAllByRole("button", { name: "Connect" })[0]!;
    fireEvent.click(btn);
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_connect")?.args.browser).toBe("chrome"));
    expect(await screen.findByRole("heading", { name: "Set up Chrome" })).toBeInTheDocument();
  });

  it("keeps command errors in the row in the words of the error", async () => {
    const message = "Another program already uses this browser connection. Paper Writer did not change it.";
    setup({
      browser_connect: () => {
        throw { kind: "Conflict", message, detail: null };
      },
    });
    render(() => (
      <>
        <BrowserSection />
        <SetupSheetHost />
      </>
    ));
    await screen.findByText("Google Chrome");
    fireEvent.click(screen.getAllByRole("button", { name: "Connect" })[0]!);
    expect(await screen.findByRole("alert")).toHaveTextContent(message);
    expect(screen.queryByRole("heading", { name: "Set up Chrome" })).toBeNull();
  });

  it("shows the no-supported-browser row", async () => {
    setup({ browser_connections: () => connections([], false) });
    render(() => <BrowserSection />);
    expect(
      await screen.findByText("Works with Chrome, Edge and Search. Install one of them to save papers from your browser."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Connect" })).toBeNull();
  });

  it("shows Move Paper Writer to Applications first and switches the buttons off", async () => {
    setup({ browser_connections: () => connections([connection("chrome"), connection("edge")], true) });
    render(() => <BrowserSection />);
    expect(await screen.findByText("Move Paper Writer to Applications first")).toBeInTheDocument();
    for (const btn of screen.getAllByRole("button", { name: "Connect" })) expect(btn).toBeDisabled();
  });

  it("returns focus to the button that opened the sheet when it closes", async () => {
    setup({ browser_connections: () => connections([connection("chrome", { state: "waiting" }), connection("edge")]) });
    render(() => (
      <>
        <BrowserSection />
        <SetupSheetHost />
      </>
    ));
    const btn = await screen.findByRole("button", { name: "Continue setup" });
    btn.focus();
    fireEvent.click(btn);
    await screen.findByRole("heading", { name: "Set up Chrome" });
    fireEvent.click(screen.getByRole("button", { name: "Finish later" }));
    await waitFor(() => expect(document.activeElement).toBe(btn));
  });
});
