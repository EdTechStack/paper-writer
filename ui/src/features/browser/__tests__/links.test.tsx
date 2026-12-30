import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { toast } from "~/components";
import { setReducedMotionOverride } from "~/design/motion";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { BrowserLink } from "../BrowserLink";
import { applyConnections, loadConnections, resetBrowserStoreForTests, sheet } from "../store";
import { connection, connections } from "./fixtures";

beforeAll(() => setReducedMotionOverride(true));
afterAll(() => setReducedMotionOverride(null));
afterEach(() => {
  clearMocks();
  resetBrowserStoreForTests();
  vi.restoreAllMocks();
});

describe("21G quiet links", () => {
  it("connects the first not-connected browser and opens the setup sheet", async () => {
    const calls: unknown[] = [];
    mockCommands({
      browser_connections: () => connections([connection("chrome"), connection("edge")]),
      browser_connect: (a) => {
        calls.push(a);
        return connection("chrome", { state: "waiting" });
      },
    });
    applyConnections(connections([connection("chrome"), connection("edge")]));
    render(() => <BrowserLink variant="empty" />);
    const link = screen.getByRole("button", { name: "Save from your browser" });
    fireEvent.click(link);
    await waitFor(() => expect(calls.length).toBe(1));
    await waitFor(() => expect(sheet()?.browser).toBe("chrome"));
    expect(sheet()?.opener).toBe(link);
  });

  it("opens the connected sheet without writing again when already connected", async () => {
    const connect = vi.fn();
    mockCommands({
      browser_connections: () =>
        connections([connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" })]),
      browser_connect: connect,
    });
    applyConnections(
      connections([connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" })]),
    );
    render(() => <BrowserLink variant="sheet" />);
    fireEvent.click(screen.getByRole("button", { name: "Save from your browser" }));
    await waitFor(() => expect(sheet()?.browser).toBe("chrome"));
    expect(connect).not.toHaveBeenCalled();
  });

  it("keeps a command error in a toast instead of losing it", async () => {
    const spy = vi.spyOn(toast, "show").mockImplementation(() => "");
    mockCommands({
      browser_connections: () => connections([connection("chrome")]),
      browser_connect: () => {
        throw {
          kind: "NotFound",
          message:
            "The browser extension is missing from this copy of Paper Writer. Reinstall Paper Writer and try again.",
          detail: null,
        };
      },
    });
    applyConnections(connections([connection("chrome")]));
    render(() => <BrowserLink variant="empty" />);
    fireEvent.click(screen.getByRole("button", { name: "Save from your browser" }));
    await waitFor(() =>
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Couldn’t open browser setup",
          meta: "The browser extension is missing from this copy of Paper Writer. Reinstall Paper Writer and try again.",
          tone: "error",
        }),
      ),
    );
  });

  it("says what to install when there is no supported browser, and writes nothing", async () => {
    const spy = vi.spyOn(toast, "show").mockImplementation(() => "");
    const connect = vi.fn();
    mockCommands({ browser_connections: () => connections([]), browser_connect: connect });
    render(() => <BrowserLink variant="empty" />);
    // Settings may be asking for the list at the same moment.
    void loadConnections();
    fireEvent.click(screen.getByRole("button", { name: "Save from your browser" }));
    await waitFor(() =>
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          meta: "Works with Chrome, Edge and Search. Install one of them to save papers from your browser.",
        }),
      ),
    );
    expect(connect).not.toHaveBeenCalled();
  });
});
