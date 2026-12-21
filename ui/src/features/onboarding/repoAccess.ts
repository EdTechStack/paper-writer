/**
 * 11F browser steps (GitHub App): when Paper Writer can't create the thesis
 * repository by itself, the user creates it on github.com and gives the app
 * access to only that repository. Meanwhile Rust polls every 3 s
 * (`github_wait_repo_access`, up to 15 min); this module tracks that wait.
 */
import { Channel } from "@tauri-apps/api/core";
import { createSignal } from "solid-js";
import { call, commands, type AppError, type RepoAccessEvent, type RepoInfo } from "~/ipc/client";

export type WaitState =
  { phase: "idle" } | { phase: "waiting" } | { phase: "timeout" } | { phase: "failed"; message: string };

const [wait, setWait] = createSignal<WaitState>({ phase: "idle" });
export { wait };

/** Test/fixture hook. */
export function setWaitForTests(s: WaitState) {
  setWait(s);
}

function failureCopy(e: AppError): string {
  if (e.kind === "Auth") return "Your GitHub sign-in expired. Use “Switch account” to reconnect.";
  if (e.kind === "Network") return "Couldn’t reach GitHub. Check your connection and try again.";
  return e.message;
}

let seq = 0;

/**
 * Wait until Paper Writer can access `<login>/<name>`. Resolves with the repo,
 * or `null` when cancelled, timed out or failed (the reason is in `wait()`).
 */
export async function waitForAccess(name: string): Promise<RepoInfo | null> {
  const mine = ++seq;
  setWait({ phase: "waiting" });
  let timedOut = false;
  let channel: Channel<RepoAccessEvent>;
  try {
    channel = new Channel<RepoAccessEvent>();
  } catch {
    setWait({ phase: "failed", message: "Couldn’t check GitHub. Try again." });
    return null;
  }
  channel.onmessage = (ev) => {
    if (ev.state === "timeout") timedOut = true;
  };
  const r = await call(commands.githubWaitRepoAccess(name, channel));
  if (mine !== seq) return null; // cancelled or superseded meanwhile
  if (r.ok) {
    setWait({ phase: "idle" });
    return r.data;
  }
  if (r.error.kind === "Cancelled") setWait({ phase: "idle" });
  else if (timedOut || r.error.message.includes("access yet")) setWait({ phase: "timeout" });
  else setWait({ phase: "failed", message: failureCopy(r.error) });
  return null;
}

/** Stop waiting (Cancel, Back, leaving the step). */
export function cancelWaitForAccess() {
  if (wait().phase === "waiting") {
    seq++;
    void call(commands.githubCancelWait());
  }
  setWait({ phase: "idle" });
}

/** Open a github.com page (new repository / app installation) in the browser. */
export async function openGithub(url: string): Promise<string | null> {
  const r = await call(commands.githubOpenUrl(url));
  return r.ok ? null : "Couldn’t open your browser. Try again.";
}
