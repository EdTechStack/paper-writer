/**
 * New Project route (Issue 11 §8, boards 18F–18K): seven calm steps beside a
 * live sample page. The shared stage frame comes from onboarding; this view
 * owns the answer store, the preview lifecycle and the step content.
 */
import { createEffect, on, onCleanup, onMount, Show } from "solid-js";
import { Button, Kbd } from "~/components";
import { Stage } from "~/components/Stage";
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { router } from "~/shell/router";
import { canCreate, prevStep, STEP_TITLE_KEY, type StepId } from "./model";
import { PreviewPanel } from "./PreviewPanel";
import { closePreview, refreshPreview } from "./preview";
import {
  ensureNewProject,
  flowAnswers,
  flowBack,
  flowCtx,
  flowDots,
  flowGoToAnswer,
  flowNext,
  flowReady,
  flowStep,
  flowSteps,
} from "./store";
import s from "./NewProject.module.css";

function closeFlow() {
  if (router.canBack()) router.back();
  else router.reset({ kind: "home", filter: "all" });
}

function activeStepPages(): HTMLElement[] {
  return [...document.querySelectorAll<HTMLElement>("[data-step-page]")].filter(
    (el) => !el.closest("[inert]") && !el.closest('[aria-hidden="true"]'),
  );
}

/** Focus the question's first field on each step. */
function focusFirstField(step: StepId) {
  const root = activeStepPages().find((el) => el.dataset.stepPage === step);
  root?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
}

function focusTitleField() {
  const root = activeStepPages().find((el) => el.dataset.stepPage === "about");
  root?.querySelector<HTMLElement>("input")?.focus();
}

const STEP_SUBTITLE = {
  kind: "newProject.step.kind.subtitle",
  about: "newProject.step.about.subtitle",
  engine: "newProject.step.engine.subtitle",
  template: "newProject.step.template.subtitle",
  fonts: "newProject.step.fonts.subtitle",
  cite: "newProject.step.cite.subtitle",
  where: "newProject.step.where.subtitle",
} as const;

export function NewProjectView() {
  onMount(() => {
    void ensureNewProject();
  });

  createEffect(() => {
    if (!flowReady()) return;
    void refreshPreview();
  });

  createEffect(
    on(
      flowStep,
      (step) => {
        const id = setTimeout(() => focusFirstField(step), 0);
        onCleanup(() => clearTimeout(id));
      },
    ),
  );

  onCleanup(() => {
    void closePreview();
  });

  const close = () => closeFlow();
  const back = () => {
    if (!flowBack()) closeFlow();
  };

  const create = () => {
    const a = flowAnswers();
    if (!a) return;
    if (!a.title.trim()) {
      // Without a title Create moves to the title field.
      flowGoToAnswer("about");
      setTimeout(focusTitleField, 0);
      return;
    }
    // Real creation is wired in the Create step of this slice.
  };

  const footer = () => (
    <div class={s.actions}>
      <Show
        when={flowStep() === "where"}
        fallback={
          <>
            <Button
              variant="primary"
              size={40}
              width={200}
              onClick={() => {
                const moved = flowNext();
                if (!moved) create();
              }}
            >
              {t("newProject.continue")}
            </Button>
            <Show when={flowStep() !== "kind"}>
              <button
                type="button"
                class={s.createNow}
                classList={{ [s.createNowPale!]: !canCreate(flowAnswers()!, flowCtx()) }}
                onClick={create}
                aria-keyshortcuts="Meta+Enter"
              >
                <span>{t("newProject.createNow")}</span>
                <Kbd keys={KEY_LABELS.modEnter} variant="hint" class={s.kbdHint} />
              </button>
            </Show>
          </>
        }
      >
        <button
          type="button"
          class={s.createPrimary}
          classList={{ [s.createNowPale!]: !canCreate(flowAnswers()!, flowCtx()) }}
          onClick={create}
          aria-keyshortcuts="Meta+Enter"
        >
          <span>{t("newProject.createProject")}</span>
          <Kbd keys={KEY_LABELS.modEnter} variant="hint" class={s.kbdOnPrimary} />
        </button>
      </Show>
    </div>
  );

  return (
    <Stage
      current={flowStep()}
      order={flowSteps()}
      classes={{
        root: s.root!,
        dragStrip: s.dragStrip!,
        backRow: s.backRow!,
        back: s.back!,
        stage: s.stage!,
        page: s.page!,
        leaving: s.leaving!,
        progress: s.progress!,
      }}
      back={
        flowReady() && prevStep(flowStep(), flowAnswers()!, flowCtx()) ? { onClick: back } : null
      }
      close={{ onClick: close, label: t("newProject.close"), class: s.close! }}
      dots={{
        count: flowDots().count,
        index: flowDots().index,
        label: t("newProject.progress"),
      }}
      footer={flowReady() ? footer() : undefined}
      footerClass={s.footer}
      renderPage={(id) => {
        const step = id as StepId;
        return (
          <Show when={flowReady()} fallback={<div class={s.question} />}>
            <div
              class={s.question}
              data-step-page={step}
              role="group"
              aria-labelledby={`np-${step}-title`}
            >
              <div class={s.questionBody}>
                <div class={s.titleBlock}>
                  <h1 id={`np-${step}-title`} class={s.title}>
                    {t(STEP_TITLE_KEY[step])}
                  </h1>
                  <p class={s.subtitle}>{t(STEP_SUBTITLE[step])}</p>
                </div>
                <div class={s.placeholderBody} data-placeholder>
                  {step}
                </div>
              </div>
            </div>
            <PreviewPanel step={step} />
          </Show>
        );
      }}
    />
  );
}
