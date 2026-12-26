import { createEffect, createSignal, For, Match, Show, Switch, type JSX } from "solid-js";
import type { ProjectKind } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { fadeTo } from "~/design/motion";
import s from "./ProjectThumb.module.css";

export type MiniLayout = "title" | "survey" | "paper";

/** Which typographic stand-in a project kind gets until its real thumbnail exists. */
export function layoutForKind(kind: ProjectKind): MiniLayout {
  if (kind === "paper") return "paper";
  if (kind === "seminar-report") return "survey";
  return "title";
}

const KIND_CAPS: Record<ProjectKind, string> = {
  "masters-thesis": "Master’s Thesis",
  "bachelors-thesis": "Bachelor’s Thesis",
  "phd-dissertation": "Doctoral Dissertation",
  paper: "Paper",
  "seminar-report": "Seminar Report",
  expose: "Exposé",
};

export type ProjectThumbProps = {
  /** `twthumb://project/<id>?h=<rev>`; decoded off-screen before it replaces the stand-in. */
  src?: string | null;
  title: string;
  kind: ProjectKind;
  author?: string | null;
  /** Secondary line on paper stand-ins ("Hoffmann · Weber · Okafor"). */
  byline?: string | null;
  /** `card` 00B grid tile (250 high, 164×214 page) · `hero` 00B hero panel (360×290, 170×232 page). */
  variant: "card" | "hero";
  children?: JSX.Element;
};

/**
 * First-page thumbnail on its tile (00B). Without a rendered thumbnail it draws
 * the design's typographic mini page; the real image swaps in without a flash
 * (overview §8 rule 8).
 */
export function ProjectThumb(props: ProjectThumbProps) {
  const [ready, setReady] = createSignal<string | null>(null);
  let img: HTMLImageElement | undefined;

  createEffect(() => {
    const src = props.src;
    if (!src) return setReady(null);
    const url = rewriteSchemeUrl(src);
    const probe = new Image();
    probe.src = url;
    probe
      .decode()
      .then(() => {
        if (props.src !== src) return;
        setReady(url);
        if (img) fadeTo(img, { opacity: [0, 1] }, "base");
      })
      .catch(() => setReady(null));
  });

  return (
    <div class={props.variant === "hero" ? s.heroPanel : s.tile}>
      <div class={props.variant === "hero" ? s.heroPage : s.page}>
        <Show
          when={ready()}
          fallback={
            <Show when={props.variant === "hero"} fallback={<CardPage {...props} />}>
              <HeroPage {...props} />
            </Show>
          }
        >
          <img ref={img} class={s.img} src={ready()!} alt="" draggable={false} />
        </Show>
      </div>
      {props.children}
    </div>
  );
}

const lines = (n: number) => Array.from({ length: n }, (_, i) => i);

function HeroPage(props: ProjectThumbProps) {
  return (
    <div class={s.heroMini} aria-hidden="true">
      <div class={s.heroHead}>
        <span class={s.logo} />
        <span class={s.headLine} />
      </div>
      <div class={s.heroGap} />
      <div class={s.heroKind}>{KIND_CAPS[props.kind].toUpperCase()}</div>
      <div class={s.heroTitle}>{props.title}</div>
      <Show when={props.author}>
        <div class={s.heroAuthor}>{props.author}</div>
      </Show>
    </div>
  );
}

function CardPage(props: ProjectThumbProps) {
  return (
    <Switch>
      <Match when={layoutForKind(props.kind) === "title"}>
        <div class={`${s.mini} ${s.centered}`} aria-hidden="true">
          <div class={s.titleGap} />
          <div class={s.kindCaps}>{KIND_CAPS[props.kind].toUpperCase()}</div>
          <div class={s.title}>{props.title}</div>
          <Show when={props.author}>
            <div class={s.byline}>{props.author}</div>
          </Show>
        </div>
      </Match>
      <Match when={layoutForKind(props.kind) === "survey"}>
        <div class={s.mini} aria-hidden="true">
          <div class={s.title}>{props.title}</div>
          <div class={s.rule} />
          <For each={lines(3)}>{() => <div class={s.line} />}</For>
          <div class={s.line} style={{ width: "60px" }} />
          <div class={s.paraGap} />
          <For each={lines(3)}>{() => <div class={s.line} />}</For>
        </div>
      </Match>
      <Match when={layoutForKind(props.kind) === "paper"}>
        <div class={s.mini} aria-hidden="true">
          <div class={s.title}>{props.title}</div>
          <Show when={props.byline ?? props.author}>
            <div class={s.byline}>{props.byline ?? props.author}</div>
          </Show>
          <div class={s.columns}>
            <div class={s.column}>
              <For each={lines(5)}>{() => <div class={s.line} />}</For>
            </div>
            <div class={s.column}>
              <div class={s.figure} />
              <For each={lines(2)}>{() => <div class={s.line} />}</For>
            </div>
          </div>
        </div>
      </Match>
    </Switch>
  );
}
