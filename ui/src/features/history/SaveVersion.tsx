/**
 * 05C "Save Milestone" popover (⌘S from any project view, the History toolbar
 * button, the palette): suggested title (selected), optional note, the area
 * summary line, ↩ saves, Esc cancels, "No changes since v24" disables it.
 */
import { createEffect, createSignal, on, Show } from "solid-js";
import { Button, Popover, Spinner, TextField } from "~/components";
import { MilestoneFlag } from "~/design/icons";
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { MilestonePreview } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { api } from "./api";
import { closeSaveVersion, saveMilestoneRequest } from "./dialogs";
import { invalidate } from "./store";
import { toastError, toastSaved } from "./toasts";
import s from "./SaveVersion.module.css";

function toolbarRect() {
  const toolbar = document.querySelector<HTMLElement>("[data-toolbar]");
  if (!toolbar) return { x: window.innerWidth - 22, y: 56, width: 1, height: 1 };
  const r = toolbar.getBoundingClientRect();
  return { x: r.right - 14, y: r.bottom, width: 1, height: 1 };
}

export function SaveVersionHost() {
  const [preview, setPreview] = createSignal<MilestonePreview | null>(null);
  const [loading, setLoading] = createSignal(false);
  const [title, setTitle] = createSignal("");
  const [note, setNote] = createSignal("");
  const [saving, setSaving] = createSignal(false);
  let input: HTMLInputElement | undefined;

  const req = () => saveMilestoneRequest();

  // Deep links (05C) wait for the suggested title instead of capturing "Preparing…".
  useScreenReady(() => !req() || !!preview());

  createEffect(
    on(req, (r) => {
      setPreview(null);
      setNote("");
      setTitle("");
      if (!r) return;
      if (r.preview) {
        setPreview(r.preview);
        setTitle(r.preview.suggested_title);
        queueMicrotask(() => input?.select());
        return;
      }
      setLoading(true);
      void api()
        .preview(r.projectId)
        .then((p) => {
          if (!p.ok) {
            toastError(t("history.save.prepareFailed"), p.error.message);
            closeSaveVersion();
            return;
          }
          setPreview(p.data);
          setTitle(p.data.suggested_title);
          queueMicrotask(() => input?.select());
        })
        .finally(() => setLoading(false));
    }),
  );

  const canSave = () => !!preview()?.has_changes && !saving() && !loading();

  const save = async () => {
    const r = req();
    const p = preview();
    if (!r || !p || !canSave()) return;
    setSaving(true);
    const res = await api().saveMilestone(r.projectId, title().trim() || p.suggested_title, note().trim() || null);
    setSaving(false);
    if (!res.ok) {
      toastError(t("history.save.saveFailed"), res.error.message);
      return;
    }
    closeSaveVersion();
    toastSaved(r.projectId, res.data.entry.label ?? p.next_label);
    invalidate(r.projectId);
  };

  const unchangedText = () => {
    const p = preview();
    if (!p) return t("history.save.preparing");
    const title = p.previous_title ? `“${p.previous_title}”` : t("history.save.lastMilestone");
    return t("history.save.unchanged", { summary: p.summary, title });
  };

  return (
    <Popover
      open={!!req()}
      onClose={closeSaveVersion}
      anchor={() => req()?.anchor ?? toolbarRect()}
      placement="bottom-end"
      offset={8}
      width={356}
      label={t("history.save.title")}
      material="menu"
      class={s.popover}
    >
      <div class={s.body} onKeyDown={(e) => e.key === "Enter" && !e.shiftKey && void save()}>
        <div class={s.head}>
          <span class={s.flag}>
            <MilestoneFlag color="var(--c-bg)" />
          </span>
          <span class={s.headTitle}>{t("history.save.title")}</span>
        </div>

        <Show
          when={!loading()}
          fallback={
            <div class={s.loading}>
              <Spinner size={16} />
            </div>
          }
        >
          <Show
            when={preview()?.has_changes}
            fallback={
              <div class={s.unchanged}>
                <p class={s.unchangedText}>{unchangedText()}</p>
                <div class={s.footer}>
                  <Button variant="secondary" size={30} onClick={closeSaveVersion}>
                    {t("history.save.close")}
                  </Button>
                  <Button size={30} disabled>
                    {t("history.save.save", { label: preview()?.next_label ?? t("history.save.fallbackLabel") })}
                  </Button>
                </div>
              </div>
            }
          >
            <TextField
              class={s.field}
              value={title()}
              onInput={setTitle}
              aria-label={t("history.save.titleLabel")}
              inputRef={(el) => {
                input = el;
                if (preview()) queueMicrotask(() => el.select());
              }}
              maxLength={48}
              placeholder={t("history.save.titlePlaceholder")}
            />
            <TextField
              class={s.noteField}
              value={note()}
              onInput={setNote}
              placeholder={t("history.save.notePlaceholder")}
              aria-label={t("history.save.noteLabel")}
            />

            <div class={s.summary}>
              <span class={s.summaryText}>{preview()!.summary}</span>
              <span class={s.summaryMeta}>
                {(() => {
                  const previous = preview()?.previous_label;
                  return previous != null ? t("history.save.since", { label: previous }) : t("history.save.first");
                })()}
                {t("history.save.backedUpAfter")}
              </span>
            </div>

            <div class={s.footer}>
              <span class={s.keys}>{t("history.save.keys", { enter: KEY_LABELS.enter })}</span>
              <Button variant="secondary" size={30} onClick={closeSaveVersion}>
                {t("history.save.cancel")}
              </Button>
              <Button size={30} disabled={!canSave()} loading={saving()} onClick={() => void save()}>
                {t("history.save.save", { label: preview()?.next_label ?? t("history.save.fallbackLabel") })}
              </Button>
            </div>
          </Show>
        </Show>
      </div>
    </Popover>
  );
}
