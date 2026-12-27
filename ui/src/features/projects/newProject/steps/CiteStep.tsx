/** 18J How do you cite? — the citation style picker itself; choosing here writes nothing until Create. */
import { createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { commands } from "~/ipc/client";
import { t } from "~/i18n";
import { StyleList, StylePage } from "~/features/citations/styles/CitationStylePicker";
import { buildGroups, TEMPLATE_DEFAULT } from "~/features/citations/styles/model";
import { AnswerChips, PreviewHint } from "../PreviewPanel";
import { defaultStyleId, type Answers, type FlowContext, type TemplateCaps } from "../model";
import { flowAnswers, flowCaps, flowCtx, setFlowCitationStyle } from "../store";
import s from "./steps.module.css";
import np from "../NewProject.module.css";

const [pointed, setPointed] = createSignal<string | null>(null);
const [hintStyle, setHintStyle] = createSignal<string | null>(null);

function citeGroups(engine: "typst" | "latex", ctx: FlowContext, caps: TemplateCaps | undefined, a: Answers, hint: string | null) {
  const fixed = caps?.fixedStyle ?? null;
  const current = fixed ? fixed.id : (a.citationStyle ?? defaultStyleId(caps, ctx, engine) ?? null);
  return {
    fixed,
    groups: buildGroups({
      engine,
      styles: ctx.styles,
      current,
      currentStyle: fixed ? { id: fixed.id, name: fixed.name, kind: fixed.kind } : undefined,
      templateDefault: defaultStyleId(caps, ctx, engine),
      locked: !!fixed,
      hintStyle: hint,
      mode: "new-project",
    }),
  };
}

/** Left half: the style list. */
export function CiteStep() {
  const a = () => flowAnswers()!;
  const ctx = () => flowCtx()!;
  const caps = () => flowCaps();
  const fixed = () => caps()?.fixedStyle ?? null;

  createEffect(() => {
    const field = a().field;
    let cancelled = false;
    if (!field.trim()) {
      setHintStyle(null);
      return;
    }
    void Promise.resolve(commands.citationsHint(field))
      .then((r) => {
        if (!cancelled) setHintStyle(r ?? null);
      })
      .catch(() => {
        if (!cancelled) setHintStyle(null);
      });
    onCleanup(() => {
      cancelled = true;
    });
  });

  createEffect(() => {
    const id = setTimeout(() => {
      const roots = [...document.querySelectorAll<HTMLElement>("[data-step-page]")].filter(
        (el) => !el.closest("[inert]") && !el.closest('[aria-hidden="true"]'),
      );
      const root = roots.find((el) => el.dataset.stepPage === "cite");
      root?.querySelector<HTMLElement>('[role="radiogroup"] [role="radio"][tabindex="0"]')?.focus();
    }, 0);
    onCleanup(() => clearTimeout(id));
  });

  const data = createMemo(() => citeGroups(a().engine, ctx(), caps(), a(), hintStyle()));

  const choose = (id: string) => {
    if (fixed()) return;
    const def = defaultStyleId(caps(), ctx(), a().engine);
    setFlowCitationStyle(id === def ? null : id);
  };

  return (
    <div class={s.citeListWrap}>
      <StyleList
        groups={data().groups}
        engine={a().engine}
        locked={!!fixed()}
        mode="new-project"
        pointed={pointed()}
        onPoint={(id) => setPointed(id)}
        onSelect={choose}
        label={t("newProject.step.cite.title")}
      />
    </div>
  );
}

/** Right half: the sample page of the pointed/checked style, answers and hint. */
export function CitePage() {
  const a = () => flowAnswers()!;
  const ctx = () => flowCtx()!;
  const caps = () => flowCaps();
  const data = createMemo(() => citeGroups(a().engine, ctx(), caps(), a(), null).groups);
  const rows = createMemo(() => data().flatMap((g) => g.rows));
  const pageRow = createMemo(() => {
    const pointedRow = rows().find((r) => r.id === pointed());
    if (pointedRow) return pointedRow;
    const checked = rows().find((r) => r.checked && r.id !== TEMPLATE_DEFAULT);
    if (checked) return checked;
    return rows().find((r) => r.page) ?? rows().find((r) => r.id !== TEMPLATE_DEFAULT);
  });

  return (
    <div class={np.live} data-live-page data-step="cite">
      <div class={s.citePageWrap}>
        <StylePage row={pageRow()} class={s.citeStylePage} />
        <AnswerChips active="cite" />
        <PreviewHint step="cite" />
      </div>
    </div>
  );
}
