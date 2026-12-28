/**
 * New Project route (Issue 11 §8, boards 18F–18K): seven calm steps beside a
 * live sample page. The shared stage frame comes from onboarding; this view
 * owns step titles, focus, the footer and the preview/install lifecycle.
 */
import { createEffect, createMemo, on, onCleanup, onMount, Show } from "solid-js";
import { Button, Kbd } from "~/components";
import { Stage, overlayOpen, usePage } from "~/components/Stage";
import { t } from "~/i18n";
import { bootstrap } from "~/shell/stores";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { router } from "~/shell/router";
import { screenCode, useScreenReady } from "~/shell/screens";
import {
  canCreate,
  previewParams,
  prevStep,
  STEP_TITLE_KEY,
  templateOf,
  type StepId,
} from "./model";
import { requiredComponents } from "../newProjectForm";
import { ensureInstalled } from "./installs";
import { PreviewPanel } from "./PreviewPanel";
import {
  closePreview,
  flowPreview,
  flowPreviewError,
  flowPreviewLoading,
  refreshPreview,
  schedulePreview,
} from "./preview";
import { AboutStep } from "./steps/AboutStep";
import { CitePage, CiteStep } from "./steps/CiteStep";
import { EngineStep } from "./steps/EngineStep";
import { FontsStep } from "./steps/FontsStep";
import { KindStep } from "./steps/KindStep";
import { TemplateStep } from "./steps/TemplateStep";
import { WhereStatus, WhereStep } from "./steps/WhereStep";
import { flowInstallRevision } from "./installs";
import {
  createProject,
  ensureNewProject,
  flowAnswers,
  flowBack,
  flowCreating,
  flowCtx,
  flowDots,
  flowGoToAnswer,
  flowNarrow,
  flowNarrowPicture,
  flowNext,
  flowReady,
  flowServerError,
  flowSource,
  flowStep,
  flowSteps,
  flowTitleError,
  refreshContext,
  setFlowNarrowMedia,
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
  if (!root) return;
  const target =
    root.querySelector<HTMLElement>("[data-autofocus]") ??
    root.querySelector<HTMLElement>('input, button, [tabindex]:not([tabindex="-1"])');
  target?.focus();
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

function StepBody(props: { step: StepId }) {
  switch (props.step) {
    case "kind":
      return <KindStep />;
    case "about":
      return <AboutStep />;
    case "engine":
      return <EngineStep />;
    case "template":
      return <TemplateStep />;
    case "fonts":
      return <FontsStep />;
    case "where":
      return <WhereStep />;
    default:
      return null;
  }
}

/** Registers ↩ (Continue / Create on the last step) with the shared stage. */
function StepPrimary(props: { step: StepId; onNext: () => void; onCreate: () => void }) {
  const page = usePage();
  createEffect(() => {
    const run = props.step === "where" ? props.onCreate : props.onNext;
    page?.setPrimary(run);
  });
  onCleanup(() => page?.setPrimary(null));
  return null;
}

function StepTitle(props: { step: StepId }) {
  const subtitle = () => {
    if (props.step === "about" && flowSource()) {
      const a = flowAnswers();
      return t("newProject.fromPrefill", {
        source: flowSource()!,
        engine: t(a?.engine === "latex" ? "newProject.engine.latex" : "newProject.engine.typst"),
      });
    }
    return t(STEP_SUBTITLE[props.step]);
  };
  return (
    <div class={s.titleBlock}>
      {/* The last step has no answer to type: focus rests here, so ↩ creates and does not open a dialog. */}
      <h1
        id={`np-${props.step}-title`}
        class={s.title}
        tabIndex={props.step === "where" ? -1 : undefined}
        data-autofocus={props.step === "where" ? "" : undefined}
      >
        {t(STEP_TITLE_KEY[props.step])}
      </h1>
      <p class={s.subtitle}>{subtitle()}</p>
    </div>
  );
}

export function NewProjectView() {
  onMount(() => {
    void ensureNewProject();
    const mq = window.matchMedia?.("(max-width: 1180px)");
    if (mq) {
      const on = (e: MediaQueryListEvent) => setFlowNarrowMedia(e.matches);
      setFlowNarrowMedia(mq.matches);
      mq.addEventListener?.("change", on);
      onCleanup(() => mq.removeEventListener?.("change", on));
    }
  });

  const paramsKey = createMemo(() => {
    const c = flowCtx();
    const a = flowAnswers();
    if (!c || !a) return null;
    const params = previewParams(a, c);
    return params ? JSON.stringify(params) : null;
  });
  createEffect(
    on(
      paramsKey,
      (key) => {
        if (key) schedulePreview(key);
      },
      { defer: false },
    ),
  );

  // When a template or engine download finishes, refresh the context and ask the page again.
  createEffect(
    on(
      flowInstallRevision,
      () => {
        if (!flowReady()) return;
        void refreshContext().then(() => refreshPreview());
      },
      { defer: true },
    ),
  );

  // Start missing downloads in the background as soon as the template/engine is known.
  createEffect(() => {
    const a = flowAnswers();
    const c = flowCtx();
    if (!a || !c || !flowReady()) return;
    // Deep links install what their board shows themselves; never start a download for a snapshot.
    if (import.meta.env.DEV && screenCode()) return;
    const tpl = templateOf(a, c);
    if (!tpl) return;
    const ids = requiredComponents(tpl, bootstrap()?.components.typst_ready ?? true, a.engine, c.latexReady);
    if (ids.length > 0) void ensureInstalled(ids);
  });

  // Memo: only a new step (or the first load) moves the focus, never an answer.
  const ready = createMemo(flowReady);
  createEffect(
    on(
      () => [flowStep(), ready()] as const,
      ([step, isReady]) => {
        if (!isReady) return;
        const id = setTimeout(() => focusFirstField(step), 0);
        onCleanup(() => clearTimeout(id));
      },
    ),
  );

  const onKey = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.isComposing) return;
    if (e.key === "Escape") {
      if (overlayOpen()) return;
      e.preventDefault();
      closeFlow();
      return;
    }
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey) {
      if (overlayOpen()) return;
      e.preventDefault();
      void create();
    }
  };
  onMount(() => {
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  onCleanup(() => {
    void closePreview();
  });

  useScreenReady(
    () => flowReady() && !flowPreviewLoading() && (!!flowPreview() || !!flowPreviewError()),
  );

  const close = () => closeFlow();
  const back = () => {
    if (!flowBack()) closeFlow();
  };

  const create = async () => {
    await createProject();
    if (flowStep() === "about" && flowTitleError()) setTimeout(focusTitleField, 0);
    else if (flowStep() !== "about" && flowTitleError() === null && !flowAnswers()?.title.trim()) {
      flowGoToAnswer("about");
      setTimeout(focusTitleField, 0);
    }
  };

  const canCreateNow = () => {
    const a = flowAnswers();
    return !!a && canCreate(a, flowCtx());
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
                if (!moved) void create();
              }}
            >
              {t("newProject.continue")}
            </Button>
            <Show when={flowStep() !== "kind"}>
              <button
                type="button"
                class={s.createNow}
                classList={{ [s.createNowPale!]: !canCreateNow() }}
                onClick={() => void create()}
                aria-keyshortcuts="Meta+Enter"
                aria-busy={flowCreating() || undefined}
              >
                <span>{flowCreating() ? t("newProject.creating") : t("newProject.createNow")}</span>
                <Kbd keys={KEY_LABELS.modEnter} variant="hint" class={s.kbdHint} />
              </button>
            </Show>
          </>
        }
      >
        <button
          type="button"
          class={s.createPrimary}
          classList={{ [s.createNowPale!]: !canCreateNow() }}
          onClick={() => void create()}
          aria-keyshortcuts="Meta+Enter"
          aria-busy={flowCreating() || undefined}
        >
          <span>{flowCreating() ? t("newProject.creating") : t("newProject.createProject")}</span>
          <Kbd keys={KEY_LABELS.modEnter} variant="hint" class={s.kbdOnPrimary} />
        </button>
      </Show>
    </div>
  );

  const renderPage = (step: StepId) => (
    <Show when={flowReady()} fallback={<div class={s.question} />}>
      <div
        class={s.question}
        data-step-page={step}
        role="group"
        aria-labelledby={`np-${step}-title`}
      >
        <div class={s.questionBody}>
          <StepPrimary
            step={step}
            onNext={() => {
              const moved = flowNext();
              if (!moved) void create();
            }}
            onCreate={() => void create()}
          />
          <StepTitle step={step} />
          <div class={s.stepScroll}>
            <Show when={step === "cite"} fallback={<StepBody step={step} />}>
              <CiteStep />
            </Show>
          </div>
          <Show when={flowServerError()}>
            <div class={s.serverError} role="alert" data-create-error>
              {flowServerError()}
            </div>
          </Show>
        </div>
      </div>
      <Show when={step === "cite"} fallback={<PreviewPanel step={step} status={step === "where" ? <WhereStatus /> : undefined} />}>
        <CitePage />
      </Show>
    </Show>
  );

  return (
    <Stage
      current={flowStep()}
      order={flowSteps()}
      rootData={{ "data-narrow": flowNarrow() ? "1" : undefined }}
      classes={{
        root: [s.root, flowNarrow() && s.narrow, flowNarrowPicture() && s.narrowPicture].filter(Boolean).join(" "),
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
      renderPage={(id) => renderPage(id as StepId)}
    />
  );
}
