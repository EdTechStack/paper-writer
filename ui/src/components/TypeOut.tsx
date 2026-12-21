/**
 * Typewriter reveal for header subtitles ("128 papers · 12 PDFs not on this
 * Mac", "46 notes"). The text types out once it is known: the first time it is
 * non-empty in this instance, and again after `replay` changes (the shell
 * toolbar passes the view, so every tab switch types once). Later changes in
 * place (a filter, a count) show at once.
 *
 * The untyped rest is laid out but invisible, so the line never changes width
 * and assistive tech always reads the whole text. Short lines take ~0.2 s,
 * long ones at most ~0.4 s. Reduced motion and instant mode (deep links) show
 * the text at once.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup } from "solid-js";
import { instantMotion, motionTimeScale, reducedMotion } from "~/design/motion";

/** Per-character delay: whole line in ≤ 400 ms, 10–22 ms a character. */
export function typeOutStep(length: number): number {
  if (length <= 0) return 0;
  return Math.min(22, Math.max(10, 400 / length));
}

/** A run of the line; an object part keeps its own class (e.g. a mono file name). */
export type TypePart = string | { text: string; class?: string };

export function TypeOut(props: { text: string | readonly TypePart[] | undefined; replay?: unknown; class?: string }) {
  const parts = createMemo((): Array<{ text: string; class?: string; at: number }> => {
    const raw = props.text === undefined ? [] : typeof props.text === "string" ? [props.text] : props.text;
    let at = 0;
    return raw.map((p) => {
      const part = typeof p === "string" ? { text: p } : p;
      const out = { ...part, at };
      at += part.text.length;
      return out;
    });
  });
  const full = () => parts().map((p) => p.text).join("");
  const [shown, setShown] = createSignal(0);
  let typedFor: { replay: unknown } | null = null;
  let frame = 0;
  const stop = () => {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
  };
  onCleanup(stop);

  createEffect(
    on(
      () => [full(), props.replay] as const,
      ([text, replay]) => {
        // Text that changes while it is still typing (e.g. the tab's subtitle
        // settling right after the switch) keeps typing; at rest it is instant.
        const typing = frame !== 0;
        stop();
        const due = text.length > 0 && (typedFor === null || typedFor.replay !== replay || typing);
        if (!due || instantMotion() || reducedMotion() || typeof requestAnimationFrame !== "function") {
          if (text.length > 0) typedFor = { replay };
          setShown(text.length);
          return;
        }
        typedFor = { replay };
        const step = typeOutStep(text.length) * motionTimeScale();
        const start = performance.now();
        setShown(0);
        const tick = () => {
          const n = Math.min(text.length, Math.floor((performance.now() - start) / step) + 1);
          setShown(n);
          frame = n < text.length ? requestAnimationFrame(tick) : 0;
        };
        frame = requestAnimationFrame(tick);
      },
    ),
  );

  return (
    <span class={props.class}>
      <For each={parts()}>
        {(part) => {
          const cut = () => Math.max(0, Math.min(part.text.length, shown() - part.at));
          return (
            <span class={part.class}>
              {part.text.slice(0, cut())}
              <span style={{ opacity: 0 }}>{part.text.slice(cut())}</span>
            </span>
          );
        }}
      </For>
    </span>
  );
}
