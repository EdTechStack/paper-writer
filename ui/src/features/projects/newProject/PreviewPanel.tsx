/**
 * Right side of New Project (18F–18K): the live sample page, the ready-made
 * caption when it is one, the answer chips (click = jump to that step) and the
 * sample-text hint.
 */
import { For, Show } from "solid-js";
import { Spinner } from "~/components";
import { t } from "~/i18n";
import type { NewProjectPreview, NewProjectPreviewPage } from "~/ipc/client";
import type { StepId } from "./model";
import { flowChips, flowGoToAnswer, flowNarrow, flowSource, flowStep, flowTemplate } from "./store";
import { flowPreview, flowPreviewError, flowPreviewLoading } from "./preview";
import p from "./PreviewPanel.module.css";
import s from "./NewProject.module.css";

/** Which pages a step shows large and which small (18M). */
export function choosePreviewPages(
  pages: readonly NewProjectPreviewPage[],
  step: StepId,
  narrow = false,
): { main: NewProjectPreviewPage[]; small: NewProjectPreviewPage[] } {
  const pick = (...keys: string[]) =>
    keys.map((key) => pages.find((page) => page.key === key)).filter((page): page is NewProjectPreviewPage => !!page);
  const first = pages[0];
  if (!first) return { main: [], small: [] };
  if (step === "about") {
    if (narrow) {
      const hit = pick("title")[0];
      return { main: hit ? [hit] : [first], small: [] };
    }
    const preferred = pick("title", "contents");
    if (preferred.length === 0) return { main: pages.slice(0, 2), small: [] };
    if (preferred.length === 1 && pages.length > 1) {
      const other = pages.find((page) => page.key !== preferred[0]!.key);
      return { main: other ? [preferred[0]!, other] : preferred, small: [] };
    }
    return { main: preferred, small: [] };
  }
  if (step === "engine") {
    const hit = pick("chapter", "title")[0];
    return { main: hit ? [hit] : [first], small: [] };
  }
  if (step === "fonts") {
    const main = pick("title", "chapter");
    const chosen = main.length > 0 ? main : [first];
    const order: Record<string, number> = {
      abstract: 0,
      contents: 1,
      "list-of-figures": 2,
      "list-of-tables": 3,
      acknowledgements: 4,
      appendix: 5,
      declaration: 6,
    };
    const small = pages
      .filter((page) => page.key !== "bibliography" && !chosen.some((c) => c.key === page.key))
      .sort((a, b) => (order[a.key] ?? 9) - (order[b.key] ?? 9));
    return { main: chosen, small };
  }
  if (step === "where") {
    const hit = pick("title")[0];
    return { main: hit ? [hit] : [first], small: [] };
  }
  const hit = pick("title")[0];
  return { main: hit ? [hit] : [first], small: [] };
}

type ReadyKind = "latex" | "missing" | "engine" | "failed";

/** Ready-made reason comes from the typed backend code, never from English words. */
function readyKind(pv: NewProjectPreview): ReadyKind {
  switch (pv.reason) {
    case "latex":
      return "latex";
    case "template-missing":
      return "missing";
    case "failed":
      return "failed";
    default:
      return "engine";
  }
}

export function ReadyMadeCaption() {
  const pv = () => flowPreview();
  const tpl = () => flowTemplate();
  const kind = () => (pv() && !pv()!.live ? readyKind(pv()!) : null);
  const name = () => tpl()?.short_name || tpl()?.name || "";
  const why = () => {
    switch (kind()) {
      case "latex":
        return t("newProject.where.readyMadeLatex");
      case "missing":
        return t("newProject.where.readyMadeMissing", { name: name() });
      case "failed":
        return t("newProject.where.readyMadeFailed");
      default:
        return t("newProject.where.readyMadeEngine");
    }
  };
  return (
    <Show when={kind()}>
      <div class={p.caption} data-ready-made>
        <div class={p.captionTitle}>{t("newProject.where.readyMadeName", { name: name() })}</div>
        <div class={p.captionBody}>{why()}</div>
      </div>
    </Show>
  );
}

export function MissingFacesLine() {
  const faces = () => flowPreview()?.missing_faces ?? [];
  return (
    <Show when={faces().length > 0}>
      <div class={p.missingFaces} data-missing-faces>
        {t("newProject.fonts.missingFaces", { faces: faces().join(", ") })}
      </div>
    </Show>
  );
}

/** The chip list; clicking one jumps to its step. */
export function AnswerChips(props: { active?: StepId; class?: string }) {
  const chips = () => flowChips();
  const active = () => props.active ?? flowStep();
  return (
    <div class={`${p.answers} ${props.class ?? ""}`} role="group" aria-label={t("newProject.answers.label")}>
      <For each={chips()}>
        {(chip) => (
          <button
            type="button"
            class={p.answer}
            classList={{ [p.answerActive!]: chip.step === active() }}
            data-answer={chip.key}
            data-changed={chip.changed || undefined}
            aria-current={chip.step === active() ? "step" : undefined}
            onClick={() => flowGoToAnswer(chip.key)}
          >
            <span>{chip.label}</span>
            <Show when={chip.changed}>
              <span class={p.changed}>{t("newProject.changed")}</span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}

export function PreviewHint(props: { step?: StepId }) {
  const step = () => props.step ?? flowStep();
  const text = () => {
    if (step() === "where") return t("newProject.answers.click");
    if (step() === "kind" && !flowSource()) return t("newProject.suggested");
    return t("newProject.sampleNote");
  };
  return <div class={p.hint}>{text()}</div>;
}

/** The right panel with live pages for the current step. */
export function PreviewPanel(props: { step?: StepId; status?: import("solid-js").JSX.Element }) {
  const step = () => props.step ?? flowStep();
  const pv = () => flowPreview();
  const pages = () => pv()?.pages ?? [];
  const chosen = () => choosePreviewPages(pages(), step(), flowNarrow());
  const ready = () => !!pv() && !pv()!.live;

  const sizeClass = () => {
    if (flowNarrow() && step() === "about") return p.sizeNarrow;
    if (step() === "about" && chosen().main.length > 1) return p.sizeAbout;
    if (step() === "fonts") return p.sizeFonts;
    if (step() === "where") return ready() ? p.sizeWhereReady : p.sizeWhere;
    if (step() === "engine") return p.sizeEngine;
    return p.sizeSingle;
  };

  return (
    <div class={s.live} data-live-page data-step={step()}>
      <Show when={flowPreviewLoading()}>
        <span class={p.cornerSpinner} data-preview-loading>
          <Spinner size={14} label={t("newProject.preview.loading")} />
        </span>
      </Show>
      <Show
        when={pages().length > 0}
        fallback={
          <div class={`${p.blankPage} ${p.sizeSingle}`} aria-hidden="true">
            <Show when={flowPreviewError()}>
              <div class={p.failed}>{t("newProject.preview.failed", { reason: flowPreviewError() ?? "" })}</div>
            </Show>
          </div>
        }
      >
        <div class={`${p.pageArea} ${sizeClass()}`} classList={{ [p.ready!]: ready() }}>
          <Show when={step() === "engine" && pv()!.live}>
            <div class={p.bothTitle}>{t("newProject.engine.bothPage")}</div>
          </Show>
          <div class={p.mainPages}>
            <For each={chosen().main}>
              {(page) => (
                <img
                  class={p.pageImg}
                  src={page.image}
                  alt={t("newProject.preview.page") + " · " + page.label}
                  draggable={false}
                  data-page-key={page.key}
                />
              )}
            </For>
          </div>
          <Show when={chosen().small.length > 0}>
            <div class={p.smallPages}>
              <For each={chosen().small}>
                {(page) => (
                  <div class={p.smallItem}>
                    <img
                      class={p.smallImg}
                      src={page.image}
                      alt={t("newProject.preview.page") + " · " + page.label}
                      draggable={false}
                      data-small-page-key={page.key}
                    />
                    <div class={p.smallLabel}>
                      {page.key === "declaration"
                        ? t("newProject.fonts.part.declaration")
                        : page.label}
                    </div>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </div>
      </Show>
      <Show when={props.status}>{props.status}</Show>
      <ReadyMadeCaption />
      <MissingFacesLine />
      <Show when={flowPreviewError() && pages().length > 0}>
        <div class={p.quietError} role="status">
          {t("newProject.preview.failed", { reason: flowPreviewError() ?? "" })}
        </div>
      </Show>
      <AnswerChips />
      <PreviewHint step={step()} />
    </div>
  );
}
