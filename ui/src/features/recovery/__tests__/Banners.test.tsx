import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { CrashReport, RepairNote } from "~/ipc/client";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { RecoveryBanners } from "../Banners";
import { resetRecoveryForTests } from "../store";

const CRASH: CrashReport = {
  id: "c1",
  kind: "unclean-exit",
  message: "Paper Writer quit unexpectedly",
  at: "2026-11-05T08:12:00Z",
  session: "demo",
  version: "0.1.0",
  detail: null,
  fatal: true,
};

const REPAIR: RepairNote = {
  id: "r1",
  kind: "manifest",
  path: "thesis.toml",
  restored_from: "thesis.toml.bak",
  damaged: "thesis.toml.corrupt",
  at: "2026-11-05T13:36:00Z",
};

afterEach(() => {
  cleanup();
  clearMocks();
  resetRecoveryForTests();
});

describe("00L crash banner", () => {
  it("shows the report once and reveals its log file", async () => {
    setBootstrapForTests(bootstrapFixture({ frozen_now: "2026-11-05T13:36:00Z", demo: true }));
    let opened: unknown;
    mockCommands({
      crash_pending: () => [CRASH],
      crash_open_logs: (args) => {
        opened = args;
        return null;
      },
    });
    router.reset({ kind: "home", filter: "all" });
    render(() => <RecoveryBanners />);
    expect(await screen.findByText("Paper Writer quit unexpectedly")).toBeTruthy();
    expect(screen.getByText(/Today at \d{2}:\d{2}/)).toBeTruthy();
    fireEvent.click(screen.getByText("Show log"));
    await waitFor(() => expect(opened).toEqual({ id: "c1" }));
  });

  it("dismisses for good", async () => {
    let dismissed: unknown;
    mockCommands({
      crash_pending: () => [CRASH],
      crash_dismiss: (args) => {
        dismissed = args;
        return true;
      },
    });
    router.reset({ kind: "home", filter: "all" });
    render(() => <RecoveryBanners />);
    await screen.findByText("Paper Writer quit unexpectedly");
    fireEvent.click(screen.getByLabelText("Dismiss"));
    await waitFor(() => expect(screen.queryByText("Paper Writer quit unexpectedly")).toBeNull());
    expect(dismissed).toEqual({ id: "c1" });
  });

  it("shows nothing for a UI error or a background-task panic report", async () => {
    setBootstrapForTests(bootstrapFixture({ frozen_now: "2026-11-05T13:36:00Z", demo: true }));
    mockCommands({
      crash_pending: () => [
        { ...CRASH, id: "ui", kind: "ui", message: "TypeError: x is not a function", fatal: false },
        { ...CRASH, id: "task", kind: "panic", message: "worker panicked", fatal: false },
      ],
    });
    router.reset({ kind: "home", filter: "all" });
    render(() => <RecoveryBanners />);
    await waitFor(() => expect(screen.queryByText("Show log")).toBeNull());
    expect(screen.queryByText("Paper Writer quit unexpectedly")).toBeNull();
  });
});

describe("03L repair banner", () => {
  it("explains the repair and shows the damaged copy in Finder", async () => {
    let revealed: unknown;
    mockCommands({
      recovery_repairs: () => [REPAIR],
      recovery_reveal: (args) => {
        revealed = args;
        return null;
      },
    });
    router.reset({ kind: "project", projectId: "p1", view: "manuscript" });
    render(() => <RecoveryBanners />);
    expect(
      await screen.findByText("Your project settings were damaged. Paper Writer restored the last good copy."),
    ).toBeTruthy();
    fireEvent.click(screen.getByText("Show details"));
    expect(await screen.findByText("Restored project settings")).toBeTruthy();
    expect(screen.getByText("thesis.toml.corrupt")).toBeTruthy();
    fireEvent.click(screen.getByText("Show in Finder"));
    await waitFor(() => expect(revealed).toEqual({ projectId: "p1", path: "thesis.toml.corrupt" }));
  });

  it("dismisses the repair note", async () => {
    let dismissed: unknown;
    mockCommands({
      recovery_repairs: () => [REPAIR],
      recovery_dismiss_repair: (args) => {
        dismissed = args;
        return true;
      },
    });
    router.reset({ kind: "project", projectId: "p1", view: "manuscript" });
    render(() => <RecoveryBanners />);
    await screen.findByText("Your project settings were damaged. Paper Writer restored the last good copy.");
    fireEvent.click(screen.getByLabelText("Dismiss"));
    await waitFor(() => expect(dismissed).toEqual({ projectId: "p1", id: "r1" }));
  });
});
