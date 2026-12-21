/**
 * Shell live regions: transient status that is not a toast (compile status,
 * autosave, zoom level) is announced to VoiceOver through one polite and one
 * assertive region. Feature views call `announce()`; they never render their own
 * live regions for shell-level status (too many regions = noisy VoiceOver).
 *
 *   announce(t("…"), { key: "compile" })       // polite: last message wins per key
 *   announce(t("…"), { priority: "assertive" }) // errors that interrupt
 */
import { createSignal } from "solid-js";
import { cx } from "~/components/lib/overlay";
import s from "./LiveRegion.module.css";

export type AnnounceOptions = {
  /** Announce without waiting for the user to pause (errors). */
  priority?: "polite" | "assertive";
  /** Repeating the same key replaces the pending message instead of stacking. */
  key?: string;
};

const [polite, setPolite] = createSignal("");
const [assertive, setAssertive] = createSignal("");
const lastByKey = new Map<string, string>();

/** Set the text of a live region. Identical repeats are ignored (they would not be read). */
export function announce(message: string, opts: AnnounceOptions = {}) {
  const key = opts.key ?? message;
  if (lastByKey.get(key) === message) return;
  lastByKey.set(key, message);
  if (opts.priority === "assertive") setAssertive(message);
  else setPolite(message);
}

/** Read the current region text (tests). */
export const announced = { polite, assertive };

/** Mount once in the shell. Visually hidden, always present for the AT tree. */
export function LiveRegion() {
  return (
    <>
      <div class={cx(s.sr)} role="status" aria-live="polite" aria-atomic="true">
        {polite()}
      </div>
      <div class={cx(s.sr)} role="alert" aria-live="assertive" aria-atomic="true">
        {assertive()}
      </div>
    </>
  );
}
