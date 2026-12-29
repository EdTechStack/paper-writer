/** 18F What are you writing? — kind cards with a small page picture, length and contents. */
import { For, Show } from "solid-js";
import { toast } from "~/components";
import { RestoreArrow } from "~/design/icons";
import { t } from "~/i18n";
import type { ProjectKind, ProjectKindInfo } from "~/ipc/client";
import { importProjectFolder } from "../../actions";
import { KIND_SENTENCE } from "../../format";
import { setFlowKind, flowAnswers, flowCtx } from "../store";
import s from "./steps.module.css";

function KindThumb(props: { kind: ProjectKind }) {
  const stacked = () =>
    props.kind === "masters-thesis" || props.kind === "bachelors-thesis" || props.kind === "phd-dissertation";
  return (
    <span class={s.kindThumb} aria-hidden="true">
      <span class={`${s.miniSheet} ${s.miniSheetBack}`}>
        <span class={s.miniBarDark} style={{ width: "24px", height: "3px", "margin-top": "8px" }} />
        <span class={s.miniBarGrey} style={{ width: "32px", height: "2px", "margin-top": "5px" }} />
        <span class={s.miniBarGrey} style={{ width: "32px", height: "2px", "margin-top": "3px" }} />
        <span class={s.miniBarGrey} style={{ width: "32px", height: "2px", "margin-top": "3px" }} />
        <span class={s.miniBarGrey} style={{ width: "32px", height: "2px", "margin-top": "3px" }} />
      </span>
      <Show when={stacked()}>
        <span class={s.miniSheet} style={{ top: "3px", left: "8px", opacity: "0.9" }}>
          <span class={s.miniBarDark} style={{ width: "22px", height: "2px", "margin-top": "10px" }} />
          <span class={s.miniBarGrey} style={{ width: "26px", height: "2px", "margin-top": "5px" }} />
          <span class={s.miniBarGrey} style={{ width: "26px", height: "2px", "margin-top": "3px" }} />
        </span>
      </Show>
      <span class={`${s.miniSheet} ${s.miniSheetFront}`}>
        <span class={s.miniBarDark} style={{ width: "28px", height: "3px", "margin-top": "12px" }} />
        <span class={s.miniBarDark} style={{ width: "20px", height: "3px", "margin-top": "3px" }} />
        <span class={s.miniBarGrey} style={{ width: "16px", height: "2px", "margin-top": "10px" }} />
        <span class={s.miniBarGrey} style={{ width: "22px", height: "2px", "margin-top": "12px" }} />
        <Show when={!stacked()}>
          <span class={s.miniBarGrey} style={{ width: "22px", height: "2px", "margin-top": "3px" }} />
          <span class={s.miniBarGrey} style={{ width: "22px", height: "2px", "margin-top": "3px" }} />
          <span class={s.miniBarGrey} style={{ width: "22px", height: "2px", "margin-top": "3px" }} />
        </Show>
      </span>
    </span>
  );
}

export function KindStep() {
  const kinds = (): ProjectKindInfo[] => flowCtx()?.kinds ?? [];
  const current = () => flowAnswers()?.kind;

  const onKeyDown = (e: KeyboardEvent) => {
    const list = kinds();
    if (list.length === 0 || !current()) return;
    const i = list.findIndex((k) => k.kind === current());
    let next: ProjectKindInfo | undefined;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") next = list[(i + 1) % list.length];
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") next = list[(i - 1 + list.length) % list.length];
    else if (e.key === "Home") next = list[0];
    else if (e.key === "End") next = list[list.length - 1];
    if (!next) return;
    e.preventDefault();
    setFlowKind(next.kind);
    queueMicrotask(() => {
      (e.currentTarget as HTMLElement)?.querySelector<HTMLElement>(`[data-kind="${next!.kind}"]`)?.focus();
    });
  };

  const importExisting = async () => {
    const r = await importProjectFolder();
    if (r.kind === "error") toast.show({ title: t("newProject.importFailed"), meta: r.message, tone: "error" });
  };

  return (
    <>
      <div
        class={s.kinds}
        role="radiogroup"
        aria-labelledby="np-kind-title"
        onKeyDown={onKeyDown}
      >
        <For each={kinds()}>
          {(info) => {
            const selected = () => current() === info.kind;
            return (
              <button
                type="button"
                role="radio"
                aria-checked={selected()}
                tabIndex={selected() ? 0 : -1}
                data-kind={info.kind}
                data-autofocus={selected() ? "" : undefined}
                class={s.kindCard}
                classList={{ [s.kindSelected!]: selected() }}
                onClick={() => setFlowKind(info.kind)}
              >
                <span class={s.kindTop}>
                  <KindThumb kind={info.kind} />
                  <span class={s.kindRadio} aria-hidden="true" />
                </span>
                <span class={s.kindNameRow}>
                  <span class={s.kindName}>{KIND_SENTENCE[info.kind] ?? info.label}</span>
                  <span class={s.kindPages}>{info.pages}</span>
                </span>
                <span class={s.kindDesc}>{info.contains}</span>
              </button>
            );
          }}
        </For>
      </div>
      <div class={s.belowCards}>
        <span class={s.changeLater}>
          <RestoreArrow size={14} color="var(--c-text-3)" />
          <span>{t("newProject.kind.later")}</span>
        </span>
        <button type="button" class={s.importLink} onClick={() => void importExisting()}>
          {t("newProject.import")}
        </button>
      </div>
    </>
  );
}
