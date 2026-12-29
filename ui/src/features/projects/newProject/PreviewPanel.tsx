/**
 * Right side of New Project (18F–18K). Which template and which fonts: the whole
 * sample document to scroll and zoom. How to write: one fixed page, because
 * Typst and LaTeX give the same one. The other steps: the title page.
 */
import { createEffect, For, Match, on, Show, Switch, type JSX } from "solid-js";
import { Spinner } from "~/components";
import { t } from "~/i18n";
import type { NewProjectPreview } from "~/ipc/client";
import { PreviewPane } from "~/features/preview/PreviewPane";
import type { StepId } from "./model";
import { flowAnswers, flowNarrow, flowSource, flowStep, flowTemplate } from "./store";
import {
  flowPreview,
  flowPreviewBuilding,
  flowPreviewError,
  markedPage,
  samplePageUrl,
  STILL_SCALE,
  type ShownPreview,
} from "./preview";
import enginePageDe from "./engine-page.de.svg";
import enginePageEn from "./engine-page.en.svg";
import p from "./PreviewPanel.module.css";
import s from "./NewProject.module.css";

/** Pages of the steps without a viewer: the title page, on step 2 with the page after it that names the parts. */
export function stillPages(pv: Pick<NewProjectPreview, "pages" | "marks">, step: StepId, narrow = false): number[] {
  const title = markedPage(pv, "title") ?? 0;
  if (step !== "about" || narrow) return [title];
  const second = markedPage(pv, "contents") ?? title + 1;
  return second !== title && second < pv.pages.length ? [title, second] : [title];
}

/**
 * Where the viewer goes when new pages arrive: the start (template) or the first
 * chapter (fonts) of another template, the page of a part just switched on, else
 * nowhere, so a new font shows at the place the reader looks at.
 */
export function viewerTarget(
  before: Pick<ShownPreview, "template" | "marks" | "live"> | null,
  next: Pick<ShownPreview, "template" | "marks" | "live">,
  step: StepId,
): { page: number; animated: boolean } | null {
  if (before?.template !== next.template) {
    return { page: step === "fonts" ? (markedPage(next, "chapter") ?? 0) : 0, animated: false };
  }
  if (!before.live || !next.live) return null;
  const added = next.marks.find((m) => !before.marks.some((b) => b.key === m.key));
  return added ? { page: added.page, animated: true } : null;
}

function Viewer(props: { step: StepId }) {
  let reveal: ((page: number, animated?: boolean) => void) | undefined;
  createEffect(
    on(flowPreview, (pv, _, before: ShownPreview | null = null) => {
      if (!pv?.pages.length) return before;
      const target = viewerTarget(before, pv, props.step);
      // After the pane has laid out the new pages.
      if (target) queueMicrotask(() => reveal?.(target.page, target.animated));
      return pv;
    }),
  );
  return (
    <div class={p.viewer} data-sample-viewer>
      <PreviewPane
        projectId="new-project"
        variant="sample"
        source={{
          pages: () => flowPreview()?.pages ?? [],
          url: (page, hash, scale) => samplePageUrl(page, hash, scale * (window.devicePixelRatio || 1)),
          nav: (nav) => (reveal = nav.revealPage),
        }}
      />
    </div>
  );
}

function StillPages(props: { step: StepId }) {
  const pages = () => {
    const pv = flowPreview();
    return pv?.pages.length ? stillPages(pv, props.step, flowNarrow()).map((i) => ({ i, hash: pv.pages[i]!.hash })) : [];
  };
  const size = () => {
    if (props.step === "about" && (pages().length > 1 || flowNarrow())) return p.sizeAbout;
    return props.step === "where" ? p.sizeWhere : undefined;
  };
  return (
    <div class={`${p.stillPages} ${size() ?? ""}`}>
      <For each={pages()} fallback={<div class={p.page} aria-hidden="true" />}>
        {(page) => (
          <img
            class={p.page}
            src={samplePageUrl(page.i, page.hash, STILL_SCALE)}
            alt={t("newProject.preview.page")}
            draggable={false}
            data-still-page={page.i}
          />
        )}
      </For>
    </div>
  );
}

function ReadyMadeCaption() {
  const name = () => flowTemplate()?.short_name || flowTemplate()?.name || "";
  const why = () => {
    switch (flowPreview()?.reason) {
      case "latex":
        return t("newProject.where.readyMadeLatex");
      case "template-missing":
        return t("newProject.where.readyMadeMissing");
      case "failed":
        return t("newProject.where.readyMadeFailed");
      default:
        return t("newProject.where.readyMadeEngine");
    }
  };
  return (
    <div data-ready-made>
      <div class={p.captionTitle}>{t("newProject.where.readyMadeName", { name: name() })}</div>
      <div class={p.captionBody}>{why()}</div>
    </div>
  );
}

export function SampleNote(props: { step?: StepId }) {
  return (
    <div class={p.hint}>
      {t(props.step === "kind" && !flowSource() ? "newProject.suggested" : "newProject.sampleNote")}
    </div>
  );
}

/** What the pages are: your choices, being built, or ready-made and why. */
function Notes(props: { step: StepId }) {
  const missing = () => flowPreview()?.missing_faces ?? [];
  return (
    <div class={p.notes} role="status">
      <Switch fallback={<SampleNote step={props.step} />}>
        <Match when={flowPreviewError()}>
          {(reason) => <div class={p.hint}>{t("newProject.preview.failed", { reason: reason() })}</div>}
        </Match>
        <Match when={flowPreviewBuilding()}>
          <div class={p.building} data-preview-building>
            <Spinner size={12} tone="muted" />
            <span>{t("newProject.preview.building")}</span>
          </div>
        </Match>
        <Match when={flowPreview() && !flowPreview()!.live}>
          <ReadyMadeCaption />
        </Match>
      </Switch>
      <Show when={missing().length > 0}>
        <div class={p.hint} data-missing-faces>
          {t("newProject.fonts.missingFaces", { faces: missing().join(", ") })}
        </div>
      </Show>
    </div>
  );
}

function EnginePage() {
  return (
    <>
      <div class={p.captionTitle}>{t("newProject.engine.bothPage")}</div>
      <img
        class={`${p.page} ${p.enginePage}`}
        src={flowAnswers()?.language === "de" ? enginePageDe : enginePageEn}
        alt={t("newProject.preview.page")}
        draggable={false}
        data-engine-page
      />
      <SampleNote />
    </>
  );
}

export function PreviewPanel(props: { step?: StepId; status?: JSX.Element }) {
  const step = () => props.step ?? flowStep();
  return (
    <div class={s.live} data-live-page data-step={step()}>
      <Switch
        fallback={
          <>
            <StillPages step={step()} />
            {props.status}
            <Notes step={step()} />
          </>
        }
      >
        <Match when={step() === "engine"}>
          <EnginePage />
        </Match>
        <Match when={step() === "template" || step() === "fonts"}>
          <Viewer step={step()} />
          <Notes step={step()} />
        </Match>
      </Switch>
    </div>
  );
}
