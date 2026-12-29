import { t } from "~/i18n";
/**
 * §B4 (Issue 3b): the reader's paper note (02A, Paper IF2-0 "Paper Info")
 * edits Summary and Open questions with the Notes live-preview editor and the
 * same format bar (B · I · H · list · checklist | @ cite · [[ link), incl. `@`
 * and `[[` completion. Since Issue 4c the note is a Notes-area file
 * (`notes/papers/<citekey>.md`): structured fields in the frontmatter, the
 * summary as the markdown body; the IPC (`paper_note_update`) is unchanged.
 *
 * Mount (reader slice): replace the Summary + Open questions blocks of the
 * paper-note panel with
 *   <PaperNoteEditor projectId citekey note={detail.note}
 *     onPatch={(p) => store.updateNote(p)} />
 * The root is `display: contents`, so "Summary", "Open questions", a flex
 * spacer and the format bar become direct children of the panel's flex
 * column (as in Paper: Summary · Open Questions · Spacer · Format Bar Wrap).
 *
 * The editor owns its drafts. The reader reloads the paper detail whenever the
 * reading progress or a highlight is saved (`library://changed`), which repeats
 * the last saved note; replacing the text with that echo would wipe whatever the
 * user has typed since the last debounce ("the summary cannot be edited", 4b #6).
 * A draft is keyed by project/citekey, so switching papers starts clean.
 */
import type { EditorView } from "@codemirror/view";
import { createSignal, onCleanup } from "solid-js";
import { cx } from "~/components";
import type { PaperNoteDto, PaperNotePatch } from "~/ipc/client";
import { FormatBar } from "./FormatBar";
import { NoteBody } from "./NoteBody";
import { noteDeps, openNoteInView } from "./noteDeps";
import { markdownToQuestions, questionsToMarkdown } from "./paperNoteModel";
import s from "./PaperNoteEditor.module.css";

const SAVE_DELAY = 600;

type Draft = { key: string; text: string };

export type PaperNoteEditorProps = {
  projectId: string;
  citekey: string;
  note: PaperNoteDto;
  /** LaTeX projects: no edits. */
  readOnly?: boolean;
  /** Bumps when the note changed underneath (undo / redo): what was typed before is dropped. */
  revision?: number;
  /** Saves a field-level patch (`paper_note_update`); debounced here. */
  onPatch: (patch: Partial<PaperNotePatch>) => void | Promise<unknown>;
  /** Open a note by id (⌘-click on a `[[link]]`). Default: the Notes view. */
  onOpenNote?: (id: string) => void;
  /** `false` = no format bar (the host renders `<FormatBar>` itself). */
  formatBar?: boolean;
  class?: string;
};

/** Debounced saver: flushes on blur and unmount. */
function debounced(save: (v: string) => void) {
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

export function PaperNoteEditor(props: PaperNoteEditorProps) {
  const [active, setActive] = createSignal<EditorView>();
  let summaryView: EditorView | undefined;

  const deps = noteDeps({
    projectId: () => props.projectId,
    selfTitle: () => "",
    openNote: (id) => {
      if (props.onOpenNote) props.onOpenNote(id);
      else openNoteInView(props.projectId, id);
    },
  });

  const key = () => `${props.projectId}/${props.citekey}`;
  // What the user typed since the last store echo; never overwritten by a reload.
  const [summaryDraft, setSummaryDraft] = createSignal<Draft | null>(null);
  const [questionsDraft, setQuestionsDraft] = createSignal<Draft | null>(null);
  const draftKey = () => `${key()}#${props.revision ?? 0}`;
  const draft = (d: Draft | null) => (d && d.key === draftKey() ? d.text : null);

  const summarySave = debounced((v) => void props.onPatch({ summary: v }));
  const questionsSave = debounced((v) => void props.onPatch({ questions: markdownToQuestions(v) }));

  const summaryDoc = () => ({
    key: `${key()}/summary`,
    body: draft(summaryDraft()) ?? props.note.summary ?? "",
    rev: 0,
  });
  const questionsDoc = () => ({
    key: `${key()}/questions`,
    body: draft(questionsDraft()) ?? questionsToMarkdown(props.note.questions),
    rev: 0,
  });

  const track = (v: EditorView | undefined, first = false) => {
    if (!v) return;
    if (first) summaryView = v;
    if (first && !active()) setActive(v);
    v.contentDOM.addEventListener("focus", () => setActive(v));
  };

  return (
    <div class={cx(s.root, props.class)}>
      <section class={s.summary} aria-label={t("research.summary")}>
        <div class={s.heading}>{t("research.summary")}</div>
        <NoteBody
          doc={summaryDoc()}
          projectId={() => props.projectId}
          variant="panel"
          readOnly={props.readOnly}
          placeholder={t("research.whatIsThisPaperAboutIn")}
          onChange={(t) => {
            if (props.readOnly) return;
            setSummaryDraft({ key: draftKey(), text: t });
            summarySave.push(t);
          }}
          onView={(v) => track(v, true)}
          extraKeys={[{ key: "Escape", run: (v) => (summarySave.flush(), v.contentDOM.blur(), true) }]}
          completion={deps.completion}
          interactions={deps.interactions}
        />
      </section>
      <section class={s.questions} aria-label={t("research.openQuestions")}>
        <div class={s.heading}>{t("research.openQuestions")}</div>
        <NoteBody
          doc={questionsDoc()}
          projectId={() => props.projectId}
          variant="panel"
          readOnly={props.readOnly}
          class={s.checklist}
          placeholder={t("research.addAQuestion")}
          onChange={(t) => {
            if (props.readOnly) return;
            setQuestionsDraft({ key: draftKey(), text: t });
            questionsSave.push(t);
          }}
          onView={(v) => track(v)}
          extraKeys={[{ key: "Escape", run: (v) => (questionsSave.flush(), v.contentDOM.blur(), true) }]}
          completion={deps.completion}
          interactions={deps.interactions}
        />
      </section>
      {props.formatBar !== false && !props.readOnly && (
        <>
          <div class={s.spacer} />
          <div class={s.barWrap}>
            <FormatBar variant="panel" view={() => active() ?? summaryView} />
          </div>
        </>
      )}
    </div>
  );
}
