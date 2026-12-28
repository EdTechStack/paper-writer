import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { setReducedMotionOverride } from "~/design/motion";
import { events } from "~/ipc/client";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import { BrowserCard } from "../BrowserCard";
import { resetBrowserStoreForTests, sheet } from "../store";
import { connection, connections } from "./fixtures";

function setup(list = connections([connection("chrome"), connection("edge"), connection("search")]), extra: Handlers = {}) {
  const calls: Array<{ cmd: string; args: Record<string, unknown> }> = [];
  mockCommands({
    browser_connections: () => list,
    browser_connect: (a) => {
      calls.push({ cmd: "browser_connect", args: a });
      return connection(a.browser as "chrome", { state: "waiting" });
    },
    ...extra,
  });
  return calls;
}

beforeAll(() => setReducedMotionOverride(true));
afterAll(() => setReducedMotionOverride(null));
afterEach(() => {
  clearMocks();
  resetBrowserStoreForTests();
});

describe("21F onboarding browser card", () => {
  it("connected: shows the badge, BibTeX wording and the connected line", async () => {
    setup(
      connections([
        connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" }),
        connection("edge"),
        connection("search"),
      ]),
    );
    render(() => <BrowserCard />);
    expect(await screen.findByText("Save papers from your browser")).toBeInTheDocument();
    expect(screen.getByText("Connected")).toBeInTheDocument();
    expect(screen.getByText("One click adds the paper you are reading, with its PDF and BibTeX.")).toBeInTheDocument();
    expect(screen.getByText("Chrome is connected. Click its Paper Writer icon on any paper.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Connect/ })).toBeNull();
  });

  it("not connected: a Connect link per installed browser opens the sheet", async () => {
    const calls = setup();
    render(() => <BrowserCard />);
    expect(await screen.findByRole("button", { name: "Connect Chrome" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Connect Edge" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Connect Search" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Connect Edge" }));
    await waitFor(() => expect(calls.find((c) => c.cmd === "browser_connect")?.args.browser).toBe("edge"));
    await waitFor(() => expect(sheet()?.browser).toBe("edge"));
  });

  it("shows the command error in the card and turns connected through BrowserChanged", async () => {
    setup(undefined, {
      browser_connect: () => {
        throw { kind: "Invalid", message: "Move Paper Writer to Applications first", detail: null };
      },
    });
    render(() => <BrowserCard />);
    fireEvent.click(await screen.findByRole("button", { name: "Connect Chrome" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Move Paper Writer to Applications first");

    await events.browserChanged.emit(
      connections([
        connection("chrome", { state: "connected", last_seen: "2026-11-05T12:36:00Z" }),
        connection("edge"),
        connection("search"),
      ]),
    );
    expect(await screen.findByText("Connected")).toBeInTheDocument();
    expect(screen.getByText("Chrome is connected. Click its Paper Writer icon on any paper.")).toBeInTheDocument();
  });

  it("is left out without Chrome, Edge or Search", async () => {
    setup(connections([]));
    render(() => <BrowserCard />);
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByText("Save papers from your browser")).toBeNull();
  });
});
