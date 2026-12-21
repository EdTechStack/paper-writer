import { t } from "~/i18n";
/**
 * Left panel of the reader (02A: floating card, 318 wide): the paper note.
 * Headline, Relevance (pill menu), Used in (cite-scan chips → editor), Cite as
 * (key + copy), then the Notes live-preview editor for Summary and Open
 * questions with its formatting bar pinned to the bottom (3b §B4, `notes`
 * slice). Every field saves through `paper_note_update`.
 *
 * `readOnly` comes from the project (LaTeX) and is the only reason the fields
 * stop accepting edits. The headline keeps its own draft so a
 * `library://changed` reload (reading progress) cannot overwrite unsaved typing.
 * An untitled paper note shows the paper's title as its headline (owner
 * 2026-12-20); typing replaces it, and clearing it brings the title back.
 */
import { createEffect, createSignal, For, on, onCleanup, Show } from "solid-js";
import { MenuPopover, toast } from "~/components";
import { Copy } from "~/design/icons";
import { PaperNoteEditor } from "~/features/notes/PaperNoteEditor";
import { editorNav } from "~/features/write/seams";
import type { PaperDetail, Relevance } from "~/ipc/client";
import { now } from "~/shell/stores";
import { ago, RELEVANCE_LABEL } from "./format";
import type { PaperStore } from "./store";
import s from "./Reader.module.css";

const SAVE_DELAY = 600;

function autosize(el: HTMLTextAreaElement) {
  el.style.height = "auto";
  el.style.height = `${el.scrollHeight}px`;
}

/** Debounced field saver: flushes on blur and on unmount. */
function useDebounced(save: (v: string) => void) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: string | null = null;
  const flush = () => {
    clearTimeout(timer);
    if (pending !== null) save(pending);
    pending = null;
  };
  onCleanup(flush);
  return {
    push(v: string) {
      pending = v;
      clearTimeout(timer);
      timer = setTimeout(flush, SAVE_DELAY);
    },
    flush,
  };
}

export function PaperNotePanel(props: { store: PaperStore; detail: PaperDetail; readOnly?: boolean }) {
  const note = () => props.detail.note;
  const [relOpen, setRelOpen] = createSignal(false);
  let relBtn!: HTMLButtonElement;

  const headline = useDebounced((v) => void props.store.updateNote({ headline: v }));
  // The revision drops the draft when undo / redo changes the note underneath.
  const paperKey = () => `${props.store.projectId}/${props.detail.row.citekey}#${props.store.noteRevision()}`;
  const [headlineDraft, setHeadlineDraft] = createSignal<{ key: string; text: string } | null>(null);
  const headlineValue = () => {
    const d = headlineDraft();
    return d && d.key === paperKey() ? d.text : (note().headline ?? props.detail.row.title);
  };
  let headlineEl: HTMLTextAreaElement | undefined;
  // Undo / redo or a reload can change the text without typing: keep the field's height in step.
  createEffect(on(headlineValue, () => headlineEl && queueMicrotask(() => headlineEl && autosize(headlineEl)), { defer: true }));

  const copyKey = async () => {
    try {
      await navigator.clipboard.writeText(`@${props.detail.row.citekey}`);
      toast.show({ title: "Copied cite key", meta: `@${props.detail.row.citekey}` });
    } catch {
      toast.show({ title: "Couldn't copy", tone: "error" });
    }
  };

  const edited = () => (note().edited ? `Paper note · edited ${ago(note().edited, now())}` : "Paper note");

  return (
    <section class={s.notePanel} aria-label={t("research.paperNote")}>
      <div class={s.noteEyebrow}>{edited()}</div>
      <div class={s.headlineWrap}>
        <textarea
          class={s.headline}
          rows={1}
          placeholder={t("research.whatITakeFromIt")}
          readOnly={props.readOnly}
          value={headlineValue()}
          ref={(el) => {
            headlineEl = el;
            queueMicrotask(() => autosize(el));
          }}
          onInput={(e) => {
            if (props.readOnly) return;
            autosize(e.currentTarget);
            setHeadlineDraft({ key: paperKey(), text: e.currentTarget.value });
            headline.push(e.currentTarget.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              e.currentTarget.blur();
            }
          }}
          onBlur={headline.flush}
        />
      </div>
      <div class={s.meta}>
        <div class={s.metaField}>
          <div class={s.metaLabel}>{t("research.relevance")}</div>
          <div>
            <button
              ref={relBtn}
              type="button"
              class={s.chip}
              classList={{ [s.chipMuted!]: note().relevance === "none" }}
              aria-haspopup="menu"
              disabled={props.readOnly}
              onClick={() => !props.readOnly && setRelOpen(true)}
            >
              {RELEVANCE_LABEL[note().relevance]}
            </button>
            <MenuPopover
              open={relOpen()}
              onClose={() => setRelOpen(false)}
              anchor={relBtn}
              label={t("research.relevance")}
              items={(["core", "supporting", "background"] as Relevance[]).map((r) => ({
                id: r,
                label: RELEVANCE_LABEL[r],
                checked: note().relevance === r,
              }))}
              onSelect={(id) => !props.readOnly && void props.store.updateNote({ relevance: id as Relevance })}
            />
          </div>
        </div>
        <Show when={props.detail.used_in.length}>
          <div class={s.metaField}>
            <div class={s.metaLabel}>{t("research.usedIn")}</div>
            <div class={s.chips}>
              <For each={props.detail.used_in}>
                {(u) => (
                  <button
                    type="button"
                    class={s.chip}
                    title={`${u.file} · line ${u.line}`}
                    onClick={() => void editorNav.open({ path: u.file, offset: u.offset, flash: true, center: true })}
                  >
                    {u.label}
                  </button>
                )}
              </For>
            </div>
          </div>
        </Show>
        <div class={s.metaField}>
          <div class={s.metaLabel}>{t("research.citeAs")}</div>
          <div class={s.citeAs}>
            <span class={s.citeKey}>@{props.detail.row.citekey}</span>
            <button type="button" class={s.copy} aria-label={t("research.copyCiteKey")} title={t("research.copyCiteKey")} onClick={() => void copyKey()}>
              <Copy size={13} />
            </button>
          </div>
        </div>
      </div>
      <PaperNoteEditor
        projectId={props.store.projectId}
        citekey={props.detail.row.citekey}
        note={note()}
        revision={props.store.noteRevision()}
        readOnly={props.readOnly}
        onPatch={(p) => props.store.updateNote(p)}
      />
    </section>
  );
}
