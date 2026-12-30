import { clearMocks, mockCommands } from "~/ipc/mock";
import { commands } from "~/ipc/client";
import { router } from "~/shell/router";
import { bootstrapFixture } from "./fixtures";
import { setBootstrapForTests } from "~/shell/stores";
import {
  installShowPaperListener,
  receiveShowPaper,
  resetShowPaperForTests,
} from "../showPaper";
import "~/features/library/screens";

const tick = () => new Promise((r) => setTimeout(r, 5));

beforeEach(() => {
  resetShowPaperForTests();
  router.reset({ kind: "home", filter: "all" });
  setBootstrapForTests(null);
});
afterEach(() => {
  clearMocks();
  resetShowPaperForTests();
  setBootstrapForTests(null);
});

describe("BrowserShowPaper route", () => {
  it("opens the project's Library with the paper selected after boot", async () => {
    mockCommands({ browser_show_paper: () => null });
    installShowPaperListener();
    receiveShowPaper({ project_id: "p1", citekey: "vaswani2017attention" });
    // Boot has not loaded yet: the request waits.
    expect(router.current()).toEqual({ kind: "home", filter: "all" });
    setBootstrapForTests(bootstrapFixture());
    await tick();
    expect(router.current()).toEqual({
      kind: "project",
      projectId: "p1",
      view: "library",
      params: { paper: "vaswani2017attention" },
    });
  });

  it("without a cite key opens only the project's Library", async () => {
    setBootstrapForTests(bootstrapFixture());
    receiveShowPaper({ project_id: "p2", citekey: null });
    await tick();
    expect(router.current()).toEqual({ kind: "project", projectId: "p2", view: "library" });
    expect((router.current() as { params?: unknown }).params).toBeUndefined();
  });

  it("listener registered before appReady catches a show that waited while the app was closed", async () => {
    // The backend starts the inbox inside app_ready, right after the first paint; a show
    // request waiting in the inbox is emitted at once. The listener must already exist.
    mockCommands({
      app_ready: () => {
        void import("~/ipc/client").then(({ events }) =>
          events.browserShowPaper.emit({ project_id: "p1", citekey: "lewis2020rag" }),
        );
        return 0;
      },
    });
    expect(installShowPaperListener()).toBe(true);
    await commands.appReady(null);
    await tick();
    setBootstrapForTests(bootstrapFixture());
    await tick();
    expect(router.current()).toEqual({
      kind: "project",
      projectId: "p1",
      view: "library",
      params: { paper: "lewis2020rag" },
    });
  });

  it("deep links 21C–21G and their side states are registered", async () => {
    const { screenCodes } = await import("~/shell/screens");
    await import("../screens");
    const codes = screenCodes();
    for (const code of [
      "21C",
      "21C.waiting",
      "21C.connected",
      "21C.menu",
      "21C.disconnected",
      "21C.silent",
      "21C.none",
      "21C.disk",
      "21D",
      "21D.connected",
      "21D.edge",
      "21D.waiting",
      "21E",
      "21F",
      "21F.off",
      "21G",
      "21G.add",
    ]) {
      expect(codes, code).toContain(code);
    }
  });
});
