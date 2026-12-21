/**
 * 05B / 05J / 05L Restore sheet (460 wide, the only confirmation in the app):
 * eyebrow HISTORY, scope-adapted title and body, "Compared with now", the two
 * radio scopes (one chapter/note/paper or the whole area), Cancel / ↺ Restore.
 * Restoring keeps the current state as a point in history and the toast offers Undo.
 */
import { createEffect, createSignal, on, Show } from "solid-js";
import { Button, Eyebrow, Radio, Sheet, Spinner } from "~/components";
import { RestoreArrow } from "~/design/icons";
import type { RestorePreview, RestoreResult } from "~/ipc/client";
import { openInEditor } from "~/features/write/nav";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { api } from "./api";
import { closeRestore, restoreTarget } from "./dialogs";
import { dropCompareCache } from "./compare";
import { invalidate } from "./store";
import { toastError, toastRestored } from "./toasts";
import s from "./RestoreSheet.module.css";

/** "Only Chapter 3 · Retrieval Strategies" → lead + detail for the radio row. */
function splitScope(label: string): { lead: string; detail: string | null } {
  const i = label.indexOf(" · ");
  return i < 0 ? { lead: label, detail: null } : { lead: label.slice(0, i), detail: label.slice(i + 3) };
}

export function RestoreSheet() {
  const target = restoreTarget;
  const [preview, setPreview] = createSignal<RestorePreview | null>(null);
  const [only, setOnly] = createSignal(true);
  const [busy, setBusy] = createSignal(false);

  // Deep links (05B/05J/05L) wait for the sheet content.
  useScreenReady(() => !target() || !!preview());

  createEffect(
    on(target, (rt) => {
      setPreview(null);
      if (!rt) return;
      void api()
        .restorePreview(rt.projectId, {
          target: rt.entry.id,
          area: rt.area,
          scope: rt.files?.length ? { paths: rt.files } : "all",
        })
        .then((r) => {
          if (!r.ok) {
            toastError(t("history.restore.prepareFailed"), r.error.message);
            closeRestore();
            return;
          }
          setPreview(r.data);
          setOnly(r.data.only_file?.default_checked ?? false);
        });
    }),
  );

  const confirm = async () => {
    const rt = target();
    const p = preview();
    if (!rt || !p || busy()) return;
    setBusy(true);
    const paths = p.only_file && only() ? [p.only_file.path] : null;
    const r = await api().restore(rt.projectId, { target: rt.entry.id, area: rt.area, scope: paths ? { paths } : "all" });
    setBusy(false);
    if (!r.ok) {
      toastError(t("history.restore.failed"), r.error.message);
      return;
    }
    const result: RestoreResult = r.data;
    closeRestore();
    dropCompareCache(rt.projectId, true);
    invalidate(rt.projectId);
    toastRestored(rt.projectId, result);
    if (result.first_change) openInEditor({ path: result.first_change.path, line: result.first_change.line }, rt.projectId);
  };

  const scope = (label: string, checked: boolean, onPick: () => void) => {
    const parts = splitScope(label);
    return (
      <button type="button" role="radio" aria-checked={checked} class={s.scopeRow} onClick={onPick}>
        <Radio checked={checked} />
        <span class={s.scopeText}>
          <span class={s.scopeLead}>{parts.lead}</span>
          <Show when={parts.detail}>
            {(detail) => <span class={s.scopeDetail}> · {detail()}</span>}
          </Show>
        </span>
      </button>
    );
  };

  return (
    <Sheet
      open={!!target()}
      onClose={closeRestore}
      onConfirm={() => void confirm()}
      width={460}
      top="250px"
      label={t("history.restore.label")}
    >
      <Show
        when={preview()}
        fallback={
          <div class={s.loading}>
            <Spinner size={18} />
          </div>
        }
      >
        {(p) => (
          <>
            <div class={s.body}>
              <Eyebrow variant="sheet">{t("history.restore.eyebrow")}</Eyebrow>
              <h2 class={s.title}>{only() && p().only_file ? p().title : p().title_all}</h2>
              <p class={s.text}>{only() && p().only_file ? p().body : p().body_all}</p>
            </div>
            <div class={s.rows}>
              <div class={s.compared}>
                <span class={s.comparedLabel}>{t("history.restore.comparedWithNow")}</span>
                <span class={s.comparedValue}>{p().compared_with_now.label}</span>
              </div>
              <div class={s.scopes} role="radiogroup" aria-label={t("history.restore.scopeLabel")}>
                <Show when={p().only_file}>
                  {(f) => scope(f().label, only(), () => setOnly(true))}
                </Show>
                {scope(p().all_label, !only() || !p().only_file, () => setOnly(false))}
              </div>
            </div>
            <div class={s.footer}>
              <Button variant="secondary" size={30} onClick={closeRestore}>
                {t("history.restore.cancel")}
              </Button>
              <Button size={30} icon={<RestoreArrow />} loading={busy()} onClick={() => void confirm()}>
                {p().button_label}
              </Button>
            </div>
          </>
        )}
      </Show>
    </Sheet>
  );
}
