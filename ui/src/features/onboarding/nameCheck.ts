/**
 * 11F repository name validation: GitHub naming rules locally (instant), then
 * availability via `github_check_name`, debounced 300 ms. Stale answers (for a
 * name the user has already changed) are dropped.
 */
import { createEffect, createSignal, on, onCleanup, type Accessor } from "solid-js";
import { call, commands } from "~/ipc/client";

export type NameStatus =
  | { status: "idle" }
  | { status: "checking" }
  | { status: "available" }
  | { status: "taken" }
  | { status: "invalid"; reason: string }
  | { status: "unknown" };

export const NAME_DEBOUNCE_MS = 300;

/** GitHub's repository naming rules (letters, digits, `-`, `_`, `.`; ≤ 100). `null` = valid. */
export function localNameProblem(name: string): string | null {
  if (!name) return "Enter a name for the repository";
  if (name.length > 100) return "Use at most 100 characters";
  if (name === "." || name === "..") return "This name is reserved on GitHub";
  if (!/^[A-Za-z0-9._-]+$/.test(name)) return "Use letters, numbers, - _ or . only";
  return null;
}

/** Inline message under the field (red), or null. */
export function nameMessage(s: NameStatus): string | null {
  if (s.status === "taken") return "Name already taken";
  if (s.status === "invalid") return s.reason;
  return null;
}

/**
 * Reactive availability check for `name()`. `enabled()` = false (fixture
 * screens, signed out) keeps it idle.
 */
export function createNameCheck(name: Accessor<string>, enabled: Accessor<boolean> = () => true): Accessor<NameStatus> {
  const [state, setState] = createSignal<NameStatus>({ status: "idle" });
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  createEffect(
    on([name, enabled], ([n, on]) => {
      clearTimeout(timer);
      const mine = ++seq;
      if (!on) return setState({ status: "idle" });
      const problem = localNameProblem(n);
      if (problem) return setState({ status: "invalid", reason: problem });
      setState({ status: "checking" });
      timer = setTimeout(async () => {
        const r = await call(commands.githubCheckName(n));
        if (mine !== seq) return;
        if (!r.ok) return setState({ status: "unknown" });
        setState(r.data.status === "invalid" ? { status: "invalid", reason: r.data.reason } : { status: r.data.status });
      }, NAME_DEBOUNCE_MS);
    }),
  );
  onCleanup(() => clearTimeout(timer));
  return state;
}
