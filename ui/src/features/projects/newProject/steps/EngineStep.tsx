/** 18H How do you want to write? — Typst or LaTeX with the same sentence as source. */
import { Lock } from "~/design/icons";
import { t, type MessageKey } from "~/i18n";
import type { EngineKind } from "~/ipc/client";
import { bootstrap } from "~/shell/stores";
import { installOf, retryInstalled } from "../installs";
import { flowAnswers, flowCtx, setFlowEngine } from "../store";
import s from "./steps.module.css";

/** Sample wording follows the project language, same sentence as the preview page. */
function sampleKey(name: string, lang: string): MessageKey {
  return `newProject.engine.sample.${name}.${lang === "de" ? "de" : "en"}` as MessageKey;
}

export function EngineStep() {
  const a = () => flowAnswers()!;
  const sample = (name: string) => t(sampleKey(name, a().language));
  const texSize = () => {
    const row = bootstrap()?.components.components.find((c) => c.id === "tex");
    return `${Math.round((row?.size || 206 * 1_000_000) / 1_000_000)} MB`;
  };
  const texState = () => installOf("tex");
  const typstState = () => installOf("typst-engine");

  const choose = (engine: EngineKind) => {
    if (a().engine !== engine) setFlowEngine(engine);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight" && e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    const next: EngineKind = a().engine === "typst" ? "latex" : "typst";
    choose(next);
    queueMicrotask(() => {
      (e.currentTarget as HTMLElement)?.querySelector<HTMLElement>(`[data-engine="${next}"]`)?.focus();
    });
  };

  const texFoot = () => {
    if (flowCtx()?.latexReady) return <span>{t("newProject.engine.installed")}</span>;
    const st = texState();
    if (st?.status === "offline") {
      return (
        <span class={s.engineNotice}>
          {t("newProject.engine.offline")}{" "}
          <button type="button" class={s.retryLink} onClick={() => retryInstalled("tex")}>
            {t("newProject.retry")}
          </button>
        </span>
      );
    }
    if (st?.status === "failed") {
      return (
        <span class={s.engineNotice}>
          {t("newProject.engine.failed")} {st.reason}{" "}
          <button type="button" class={s.retryLink} onClick={() => retryInstalled("tex")}>
            {t("newProject.retry")}
          </button>
        </span>
      );
    }
    return <span>{t("newProject.engine.latexSize", { size: texSize() })}</span>;
  };

  const typstFoot = () => {
    const st = typstState();
    if (st?.status === "downloading") return <span>{t("newProject.engine.typstPreparing")}</span>;
    if (st?.status === "offline") {
      return (
        <span class={s.engineNotice}>
          {t("newProject.toast.typstDeferred")}{" "}
          <button type="button" class={s.retryLink} onClick={() => retryInstalled("typst-engine")}>
            {t("newProject.retry")}
          </button>
        </span>
      );
    }
    if (st?.status === "failed") {
      return (
        <span class={s.engineNotice}>
          {t("newProject.toast.typstDeferred")} {st.reason}{" "}
          <button type="button" class={s.retryLink} onClick={() => retryInstalled("typst-engine")}>
            {t("newProject.retry")}
          </button>
        </span>
      );
    }
    return <span>{t("newProject.engine.installed")}</span>;
  };

  return (
    <>
      <div class={s.options} role="radiogroup" aria-labelledby="np-engine-title" onKeyDown={onKeyDown}>
        <button
          type="button"
          role="radio"
          aria-checked={a().engine === "typst"}
          data-engine="typst"
          data-autofocus={a().engine === "typst" ? "" : undefined}
          tabIndex={a().engine === "typst" ? 0 : -1}
          class={s.engineCard}
          classList={{ [s.engineSelected!]: a().engine === "typst" }}
          onClick={() => choose("typst")}
        >
          <span class={s.engineRadio} aria-hidden="true" />
          <span class={s.engineBody}>
            <span class={s.engineTitleRow}>
              <span class={s.engineName}>{t("newProject.engine.typst")}</span>
              <span class={s.recommended}>{t("newProject.engine.recommended")}</span>
            </span>
            <span class={s.engineDesc}>{t("newProject.engine.typstSub")}</span>
            <span class={s.sourceBox}>
              <span>
                <span class={s.synKeyword}>=</span> <span>{sample("title")}</span>
              </span>
              <span>
                <span>{sample("before")}</span>{" "}
                <span class={s.synKeyword}>*</span>
                <span class={s.synKeyword}>{sample("fixed")}</span>
                <span class={s.synKeyword}>*</span> <span>{sample("after")}</span>
              </span>
              <span>
                <span>{sample("cite")}</span>
                <span class={s.synString}>{sample("page")}</span>.
              </span>
            </span>
            <span class={s.engineFoot}>{typstFoot()}</span>
          </span>
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={a().engine === "latex"}
          data-engine="latex"
          data-autofocus={a().engine === "latex" ? "" : undefined}
          tabIndex={a().engine === "latex" ? 0 : -1}
          class={s.engineCard}
          classList={{ [s.engineSelected!]: a().engine === "latex" }}
          onClick={() => choose("latex")}
        >
          <span class={s.engineRadio} aria-hidden="true" />
          <span class={s.engineBody}>
            <span class={s.engineTitleRow}>
              <span class={s.engineName}>{t("newProject.engine.latex")}</span>
            </span>
            <span class={s.engineDesc}>{t("newProject.engine.latexSub")}</span>
            <span class={s.sourceBox}>
              <span>
                <span class={s.synKeyword}>{"\\chapter"}</span>
                <span class={s.synString}>{"{"}</span>
                <span class={s.synString}>{sample("title")}</span>
                <span class={s.synString}>{"}"}</span>
              </span>
              <span>
                <span>{sample("before")}</span>{" "}
                <span class={s.synKeyword}>{"\\textbf"}</span>
                <span class={s.synString}>{"{"}</span>
                <span class={s.synString}>{sample("fixed")}</span>
                <span class={s.synString}>{"}"}</span> <span>{sample("after")}</span>
              </span>
              <span>
                <span class={s.synKeyword}>{"\\autocite"}</span>
                <span class={s.synString}>{sample("numericPage")}</span>
                <span class={s.synRef}>{"{"}{sample("key")}{"}"}</span>.
              </span>
            </span>
            <span class={s.engineFoot}>{texFoot()}</span>
          </span>
        </button>
      </div>
      <div class={s.cantChange}>
        <Lock size={12} color="var(--c-text-3)" />
        <span>{t("newProject.engine.cantChange")}</span>
      </div>
    </>
  );
}
