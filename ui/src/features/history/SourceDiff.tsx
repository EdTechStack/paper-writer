/**
 * Source compare (05A "Source" / 05I): the file read like the Write editor, with
 * modified lines as ONE line and inline word marks (removed red strike, added
 * green underline). Fully added lines are a green band; fully removed lines are a
 * red strike row. Pure diff model in `sourceLines.ts`.
 */
import { createMemo, createSignal, For, onCleanup, onMount } from "solid-js";
import { t } from "~/i18n";
import s from "./SourceDiff.module.css";
import { sourceDiff, type LineSeg } from "./sourceLines";

export type SourceDiffHandle = { next: () => void; prev: () => void };

export type SourceDiffProps = {
  path: string;
  base: string;
  target: string;
  /** Receives next/previous-change commands (J/K, pill arrows). */
  ref?: (h: SourceDiffHandle) => void;
};

function scrollParent(el: HTMLElement | undefined): HTMLElement | null {
  let p = el?.parentElement ?? null;
  while (p) {
    if (p.scrollHeight > p.clientHeight + 1) return p;
    p = p.parentElement;
  }
  return null;
}

export function SourceDiff(props: SourceDiffProps) {
  let host!: HTMLDivElement;
  const model = createMemo(() => sourceDiff(props.base, props.target));
  const [current, setCurrent] = createSignal(-1);
  const rowRefs = new Map<number, HTMLElement>();

  const goTo = (index: number) => {
    const changes = model().changes;
    if (!changes.length) return;
    const next = Math.max(0, Math.min(index, changes.length - 1));
    setCurrent(next);
    const el = rowRefs.get(changes[next]!);
    const parent = scrollParent(host);
    if (!el || !parent) return;
    const top = el.offsetTop - Math.round(parent.clientHeight * 0.3);
    parent.scrollTop = Math.max(0, top);
  };

  onMount(() => {
    props.ref?.({
      next: () => goTo(current() + 1),
      prev: () => goTo(current() <= 0 ? 0 : current() - 1),
    });
    // Like the rendered view: start at the first change, not line 1.
    window.setTimeout(() => goTo(0), 0);
  });
  onCleanup(() => rowRefs.clear());

  const seg = (x: LineSeg) => (
    <span class={x.kind === "insert" ? s.ins : x.kind === "delete" ? s.del : undefined}>{x.text}</span>
  );

  return (
    <div ref={host} class={s.source} data-source-diff aria-label={t("history.source.label", { path: props.path })}>
      <For each={model().rows}>
        {(row, i) =>
          row.kind === "collapsed" ? (
            <div class={s.collapsed}>{t("history.source.unchanged", { count: row.count })}</div>
          ) : (
            <div
              ref={(el) => rowRefs.set(i(), el)}
              class={s.line}
              data-status={row.line.status}
            >
              <span class={s.num}>{row.line.number ?? ""}</span>
              <span class={s.text}>
                <For each={row.line.segs}>{(x) => seg(x)}</For>
              </span>
            </div>
          )
        }
      </For>
    </div>
  );
}
