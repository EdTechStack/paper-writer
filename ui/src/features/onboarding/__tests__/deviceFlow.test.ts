import type { Channel } from "@tauri-apps/api/core";
import type { DeviceFlowEvent } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { cancelSignIn, flow, FLOW_ERROR_COPY, reduceFlow, setFlowForTests, sheetOpen, signIn, type FlowState } from "../deviceFlow";

const code = { user_code: "WDJB-MJHT", verification_uri: "https://github.com/login/device", expires_in: 900, interval: 5 };
const account = { login: "lenahoffmann", name: "Lena Hoffmann", avatar_url: null, needs_reconnect: false };

describe("device flow reducer", () => {
  const requesting: FlowState = { phase: "requesting" };

  it("shows the code, keeps waiting, then succeeds", () => {
    let s = reduceFlow(requesting, { state: "code", code, copied: true });
    expect(s).toEqual({ phase: "code", code, copied: true });
    s = reduceFlow(s, { state: "waiting" });
    expect(s.phase).toBe("code");
    s = reduceFlow(s, { state: "success", account });
    expect(s).toEqual({ phase: "success", account });
  });

  it("maps expired, denied and unconfigured to friendly inline errors", () => {
    expect(reduceFlow(requesting, { state: "expired" })).toMatchObject({ error: "expired", message: FLOW_ERROR_COPY.expired });
    expect(reduceFlow(requesting, { state: "denied" })).toMatchObject({ error: "denied" });
    expect(reduceFlow(requesting, { state: "failed", message: "GitHub isn't configured yet" })).toMatchObject({
      error: "not-configured",
      message: expect.stringContaining("GitHub isn’t configured yet"),
    });
  });

  it("ignores events after a terminal state or a cancel", () => {
    const done: FlowState = { phase: "success", account };
    expect(reduceFlow(done, { state: "expired" })).toBe(done);
    const idle: FlowState = { phase: "idle" };
    expect(reduceFlow(idle, { state: "code", code, copied: false })).toBe(idle);
  });
});

describe("signIn()", () => {
  afterEach(() => {
    clearMocks();
    setFlowForTests({ phase: "idle" });
  });

  it("streams Channel events into the sheet state and resolves with the account", async () => {
    const seen: string[] = [];
    mockCommands({
      github_sign_in: async (args) => {
        const ch = args.onEvent as Channel<DeviceFlowEvent>;
        ch.onmessage({ state: "code", code, copied: true });
        seen.push(flow().phase);
        expect(sheetOpen()).toBe(true);
        ch.onmessage({ state: "waiting" });
        ch.onmessage({ state: "success", account });
        return account;
      },
    });
    await expect(signIn()).resolves.toEqual(account);
    expect(seen).toEqual(["code"]);
    expect(flow()).toEqual({ phase: "success", account });
    expect(sheetOpen()).toBe(false);
  });

  it("turns a rejected command into an inline error", async () => {
    mockCommands({
      github_sign_in: () => Promise.reject({ kind: "Auth", message: "GitHub isn't configured yet", detail: null }),
    });
    await expect(signIn()).resolves.toBeNull();
    expect(flow()).toMatchObject({ phase: "error", error: "not-configured" });
  });

  it("Cancel closes the sheet and stops polling", async () => {
    const cancel = vi.fn(() => null);
    let release!: () => void;
    mockCommands({
      github_sign_in: (args) => {
        (args.onEvent as Channel<DeviceFlowEvent>).onmessage({ state: "code", code, copied: false });
        return new Promise((_, reject) => (release = () => reject({ kind: "Cancelled", message: "cancelled", detail: null })));
      },
      github_cancel_sign_in: cancel,
    });
    const pending = signIn();
    await Promise.resolve();
    expect(sheetOpen()).toBe(true);
    cancelSignIn();
    expect(sheetOpen()).toBe(false);
    expect(cancel).toHaveBeenCalled();
    release();
    await expect(pending).resolves.toBeNull();
    expect(flow()).toEqual({ phase: "idle" });
  });
});
