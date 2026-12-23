/**
 * GitHub device flow on 11E / 11F (Issue 1 §8.3, overview §1.3 gap): a small
 * sheet shows the user code while Rust polls GitHub. The state machine is a
 * pure reducer over `DeviceFlowEvent`s (unit-tested); `signIn()` wires it to
 * `github_sign_in` (Channel events) and `github_cancel_sign_in`.
 */
import { Channel } from "@tauri-apps/api/core";
import { createSignal } from "solid-js";
import { call, commands, type AppError, type DeviceCode, type DeviceFlowEvent, type GithubAccount } from "~/ipc/client";
import { computer } from "~/lib/platform";

export type FlowError = "expired" | "denied" | "not-configured" | "network" | "failed";

export type FlowState =
  | { phase: "idle" }
  | { phase: "requesting" }
  | { phase: "code"; code: DeviceCode; copied: boolean }
  | { phase: "success"; account: GithubAccount }
  | { phase: "error"; error: FlowError; message: string };

/** Friendly inline copy for each failure (shown under the 11E/11F actions). */
export const FLOW_ERROR_COPY: Record<FlowError, string> = {
  expired: "The code expired before GitHub confirmed it. Try again to get a new one.",
  denied: `GitHub sign-in was cancelled in the browser. Try again, or keep versions only on this ${computer}.`,
  "not-configured": `GitHub isn’t configured yet. Keep versions on this ${computer} for now — you can connect later in Settings.`,
  network: "Couldn’t reach GitHub. Check your connection and try again.",
  failed: "GitHub sign-in didn’t work. Try again in a moment.",
};

function classify(message: string): FlowError {
  const m = message.toLowerCase();
  if (m.includes("isn't configured") || m.includes("isn’t configured") || m.includes("not configured")) return "not-configured";
  if (m.includes("expired")) return "expired";
  if (m.includes("denied")) return "denied";
  return "failed";
}

/** Pure transition function. Events after a terminal state are ignored. */
export function reduceFlow(state: FlowState, ev: DeviceFlowEvent): FlowState {
  if (state.phase === "idle" || state.phase === "success" || state.phase === "error") return state;
  switch (ev.state) {
    case "code":
      return { phase: "code", code: ev.code, copied: ev.copied };
    case "waiting":
      return state;
    case "success":
      return { phase: "success", account: ev.account };
    case "expired":
      return { phase: "error", error: "expired", message: FLOW_ERROR_COPY.expired };
    case "denied":
      return { phase: "error", error: "denied", message: FLOW_ERROR_COPY.denied };
    case "failed": {
      const error = classify(ev.message);
      return { phase: "error", error, message: FLOW_ERROR_COPY[error] };
    }
  }
}

/** The command itself rejected (before or instead of a terminal event). */
export function flowFromError(state: FlowState, e: AppError): FlowState {
  if (state.phase === "success" || state.phase === "error" || state.phase === "idle") return state;
  if (e.kind === "Cancelled") return { phase: "idle" };
  const error: FlowError = e.kind === "Network" ? "network" : classify(e.message);
  return { phase: "error", error, message: FLOW_ERROR_COPY[error] };
}

const [flow, setFlow] = createSignal<FlowState>({ phase: "idle" });
export { flow };

/** The code sheet is visible while a code is being requested or shown. */
export const sheetOpen = () => flow().phase === "requesting" || flow().phase === "code";

/** Test/fixture hook. */
export function setFlowForTests(s: FlowState) {
  setFlow(s);
}

/**
 * Run the device flow. Resolves with the account on success, `null` on
 * cancel/failure (the failure is in `flow()` as an inline error).
 */
export async function signIn(): Promise<GithubAccount | null> {
  if (sheetOpen()) return null;
  setFlow({ phase: "requesting" });
  let channel: Channel<DeviceFlowEvent>;
  try {
    channel = new Channel<DeviceFlowEvent>();
  } catch {
    setFlow({ phase: "error", error: "failed", message: FLOW_ERROR_COPY.failed });
    return null;
  }
  channel.onmessage = (ev) => setFlow((s) => reduceFlow(s, ev));
  const r = await call(commands.githubSignIn(channel));
  if (r.ok) {
    setFlow((s) => (s.phase === "idle" ? s : { phase: "success", account: r.data }));
    return flow().phase === "success" ? r.data : null;
  }
  setFlow((s) => flowFromError(s, r.error));
  return null;
}

/** "Cancel" in the sheet (or Esc). */
export function cancelSignIn() {
  setFlow({ phase: "idle" });
  void call(commands.githubCancelSignIn());
}

/** Clear an inline error (e.g. when the user changes the 11E choice). */
export function clearFlowError() {
  if (flow().phase === "error" || flow().phase === "success") setFlow({ phase: "idle" });
}
