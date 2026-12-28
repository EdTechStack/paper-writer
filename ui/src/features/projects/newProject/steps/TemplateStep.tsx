/** 18I Which template? — pictures that scroll, the selected one outlined in blue. */
import { createSignal, For, Show } from "solid-js";
import { Spinner } from "~/components";
import { CheckBold } from "~/design/icons";
import { t } from "~/i18n";
import type { TemplateInfo } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { templatesForKind } from "../../newProjectForm";
import { installOf, retryInstalled } from "../installs";
import { flowAnswers, flowCtx, setFlowTemplate } from "../store";
import s from "./steps.module.css";

function MiniCover(props: { name: string; thesis?: boolean; logo?: boolean }) {
  const isReport = () => props.name === "plain-report";
  return (
    <span class={s.miniPage} aria-hidden="true">
      <Show
        when={isReport()}
        fallback={
          <>
            <Show when={props.logo}>
              <span class={s.miniLogo}>
                <span class={s.miniLogoBar} />
                <span class={s.miniLogoText}>{t("newProject.template.sample.university")}</span>
              </span>
            </Show>
            <span class={s.miniCover}>
              <Show when={props.thesis}>
                <span class={s.miniThesis}>{t("newProject.template.sample.thesis")}</span>
              </Show>
              <Show when={!props.thesis && !props.logo}>
                <span class={s.miniRule} />
              </Show>
              <span class={s.miniTitle}>{t("newProject.template.sample.title")}</span>
              <Show when={!props.thesis && !props.logo}>
                <span class={s.miniRule} />
              </Show>
              <span class={s.miniAuthor}>{t("newProject.template.sample.author")}</span>
            </span>
            <span class={s.miniFoot}>
              <span>{t("newProject.template.sample.supervisor")}</span>
              <span>{t("newProject.template.sample.prof")}</span>
            </span>
          </>
        }
      >
        <span class={s.miniReportTitle}>{t("newProject.template.sample.title")}</span>
        <span class={s.miniReportAuthor}>{t("newProject.template.sample.author")}</span>
        <span class={s.miniHeading}>{t("newProject.template.sample.section1")}</span>
        <span class={s.miniLine} style={{ width: "100%" }} />
        <span class={s.miniLine} style={{ width: "92%" }} />
        <span class={s.miniLine} style={{ width: "86%" }} />
        <span class={s.miniLine} style={{ width: "96%" }} />
        <span class={s.miniLine} style={{ width: "70%" }} />
        <span class={s.miniHeading}>{t("newProject.template.sample.section2")}</span>
        <span class={s.miniLine} style={{ width: "100%" }} />
        <span class={s.miniLine} style={{ width: "88%" }} />
        <span class={s.miniLine} style={{ width: "94%" }} />
        <span class={s.miniLine} style={{ width: "72%" }} />
      </Show>
    </span>
  );
}

function TemplateCard(props: { tpl: TemplateInfo; selected: boolean; onPick: () => void }) {
  const [imgFailed, setImgFailed] = createSignal(false);
  const src = () => (props.tpl.preview_url && !imgFailed() ? rewriteSchemeUrl(props.tpl.preview_url) : null);
  const sub = () => {
    const tpl = props.tpl;
    if (tpl.unofficial) return t("newProject.template.unofficial");
    if (tpl.id === "plain-report") return t("newProject.template.noLogo");
    return tpl.badge ?? t(tpl.engine === "latex" ? "newProject.engine.latex" : "newProject.engine.typst");
  };
  return (
    <button
      type="button"
      role="radio"
      aria-checked={props.selected}
      tabIndex={props.selected ? 0 : -1}
      data-template={props.tpl.id + (props.tpl.variant ? `:${props.tpl.variant}` : "")}
      data-autofocus={props.selected ? "" : undefined}
      class={s.templateCard}
      classList={{ [s.templateSelected!]: props.selected }}
      onClick={props.onPick}
    >
      <span class={s.templatePreview}>
        <Show
          when={src()}
          fallback={
            <MiniCover
              name={props.tpl.id}
              logo={props.tpl.id === "uni-ms-thesis"}
              thesis={props.tpl.id === "uni-ms-thesis" || props.tpl.engine === "latex"}
            />
          }
        >
          <img
            class={s.templatePreviewImg}
            src={src()!}
            alt=""
            draggable={false}
            onError={() => setImgFailed(true)}
          />
        </Show>
        <Show when={props.selected}>
          <span class={s.templateCheck} aria-hidden="true">
            <CheckBold size={10} strokeWidth={1.8} color="#ffffff" />
          </span>
        </Show>
      </span>
      <span class={s.templateName}>{props.tpl.short_name || props.tpl.name}</span>
      <span class={s.templateSub}>{sub()}</span>
    </button>
  );
}

export function TemplateStep() {
  const a = () => flowAnswers()!;
  const ctx = () => flowCtx()!;
  const list = () => templatesForKind(ctx().templates, a().kind, a().engine);
  const keyOf = (tpl: TemplateInfo) => `${tpl.id}:${tpl.variant ?? ""}`;
  const currentKey = () => `${a().templateId}:${a().templateVariant ?? ""}`;
  const tplState = () => {
    const tpl = list().find((x) => keyOf(x) === currentKey());
    return tpl && !tpl.installed ? installOf(`template:${tpl.id}`) : undefined;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const rows = list();
    if (rows.length === 0) return;
    const at = Math.max(0, rows.findIndex((x) => keyOf(x) === currentKey()));
    let next: TemplateInfo | undefined;
    const cols = 3;
    if (e.key === "ArrowRight") next = rows[at + 1];
    else if (e.key === "ArrowLeft") next = rows[at - 1];
    else if (e.key === "ArrowDown") next = rows[at + cols];
    else if (e.key === "ArrowUp") next = rows[at - cols];
    else if (e.key === "Home") next = rows[0];
    else if (e.key === "End") next = rows[rows.length - 1];
    if (!next) return;
    e.preventDefault();
    setFlowTemplate(next);
    queueMicrotask(() => {
      const el = (e.currentTarget as HTMLElement)?.querySelector<HTMLElement>(
        `[data-template="${keyOf(next!)}"]`,
      );
      el?.focus();
      el?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    });
  };

  return (
    <>
      <Show
        when={list().length > 0}
        fallback={<div class={s.templateNotice}>{t("newProject.template.none")}</div>}
      >
        <div class={s.templateScroll}>
          <div
            class={s.templateGrid}
            role="radiogroup"
            aria-labelledby="np-template-title"
            onKeyDown={onKeyDown}
          >
            <For each={list()}>
              {(tpl) => (
                <TemplateCard
                  tpl={tpl}
                  selected={keyOf(tpl) === currentKey()}
                  onPick={() => setFlowTemplate(tpl)}
                />
              )}
            </For>
          </div>
        </div>
      </Show>
      <Show when={tplState()}>
        {(state) => (
          <div class={s.templateNotice} role="status">
            <Show
              when={state().status === "downloading"}
              fallback={
                <Show
                  when={state().status === "installed"}
                  fallback={
                    <span class={s.templateError}>
                      {state().status === "offline"
                        ? t("newProject.engine.offline")
                        : t("newProject.template.downloadFailed", {
                            reason: state().reason ?? "",
                          })}{" "}
                      <button
                        type="button"
                        class={s.retryLink}
                        onClick={() => retryInstalled(`template:${a().templateId}`)}
                      >
                        {t("newProject.retry")}
                      </button>
                    </span>
                  }
                >
                  <span />
                </Show>
              }
            >
              <Spinner size={12} label={t("newProject.template.downloading")} />
              <span>{t("newProject.template.downloading")}</span>
            </Show>
          </div>
        )}
      </Show>
    </>
  );
}
