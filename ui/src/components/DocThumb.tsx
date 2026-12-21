/* eslint-disable local/no-literal-string -- the fallback mini page is decorative sample text (aria-hidden) */
import { createEffect, createSignal, For, Show, type JSX } from "solid-js";
import { fadeTo } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./DocThumb.module.css";

export type DocThumbProps = {
  /** Rendered first page (`twthumb://…`). Without it (or on error) a typographic mini page is drawn. */
  src?: string | null;
  /** Shown on the fallback page. */
  title?: string;
  /** Small caps line above the title on the fallback ("MASTER'S THESIS"). */
  kind?: string;
  author?: string;
  /** Tile height (00D: 280). The page keeps A4-ish proportions. */
  height?: number;
  /** Page width (00D: 188 → 244 high). */
  pageWidth?: number;
  /** `bottom` page rises from the tile bottom (00D, 00B cards) · `center`. */
  align?: "bottom" | "center";
  /** `canvas` (#F1F2F6 tile) · `hero` (00B tinted panel) · `none`. */
  tile?: "canvas" | "hero" | "none";
  /** Overlay content (status chip, engine pill) positioned by the caller. */
  children?: JSX.Element;
  class?: string;
};

/**
 * Document thumbnail on a canvas card (overview §7.5). The image is decoded
 * off-screen before it replaces the fallback, so it never flashes (rule 8).
 */
export function DocThumb(props: DocThumbProps) {
  const [ready, setReady] = createSignal<string | null>(null);
  let img: HTMLImageElement | undefined;

  createEffect(() => {
    const src = props.src;
    if (!src) return setReady(null);
    const probe = new Image();
    probe.src = src;
    probe
      .decode()
      .then(() => {
        setReady(src);
        if (img) fadeTo(img, { opacity: [0, 1] }, "base");
      })
      .catch(() => setReady(null));
  });

  const pageW = () => props.pageWidth ?? 188;
  const pageH = () => Math.round(pageW() * 1.298);

  return (
    <div
      class={cx(s.tile, s[props.tile ?? "canvas"], props.align === "center" && s.center, props.class)}
      style={{ height: `${props.height ?? 280}px` }}
    >
      <div class={s.page} style={{ width: `${pageW()}px`, height: `${pageH()}px` }}>
        <Show when={ready()} fallback={<MiniPage title={props.title} kind={props.kind} author={props.author} />}>
          <img ref={img} class={s.img} src={ready()!} alt="" draggable={false} />
        </Show>
      </div>
      {props.children}
    </div>
  );
}

/** Typographic stand-in page (00D card pages): serif title + grey text lines. */
function MiniPage(props: { title?: string; kind?: string; author?: string }) {
  const col = (n: number, last: number) => [...Array.from({ length: n }, () => 100), last];
  return (
    <div class={s.mini} aria-hidden="true">
      <Show when={props.kind}>
        <div class={s.kind}>{props.kind}</div>
      </Show>
      <div class={s.title}>{props.title ?? "Untitled"}</div>
      <Show when={props.author}>
        <div class={s.author}>{props.author}</div>
      </Show>
      <div class={s.gap} />
      <div class={s.columns}>
        <div class={s.column}>
          <div class={s.heading}>Abstract</div>
          <For each={col(4, 70)}>{(w) => <div class={s.line} style={{ width: `${w}%` }} />}</For>
          <div class={s.heading}>1 Introduction</div>
          <For each={col(5, 50)}>{(w) => <div class={s.line} style={{ width: `${w}%` }} />}</For>
        </div>
        <div class={s.column}>
          <For each={col(2, 100)}>{(w) => <div class={s.line} style={{ width: `${w}%` }} />}</For>
          <div class={s.figure} />
          <For each={col(4, 60)}>{(w) => <div class={s.line} style={{ width: `${w}%` }} />}</For>
        </div>
      </div>
    </div>
  );
}

/**
 * Mini page icon for paper rows / autocomplete (03A): 22×28 white page with a
 * title bar and lines; the yellow line marks papers with highlights.
 */
export function PaperThumb(props: { highlighted?: boolean; class?: string }) {
  return (
    <span class={cx(s.paper, props.class)} aria-hidden="true">
      <span class={s.paperTitle} />
      <span class={s.paperLine} />
      <span class={cx(s.paperLine, props.highlighted && s.paperHl)} />
      <span class={s.paperLine} />
    </span>
  );
}
