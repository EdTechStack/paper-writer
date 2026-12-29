import { t } from "~/i18n";
/**
 * 03J (Paper 148R-0 "Notes Column"): a note opened in the Notes pane by
 * double-clicking its card. Header "‹ Notes" + pop-out, then the full note
 * (eyebrow, title, `@key` · meta, the editable body), "Highlights & margin
 * notes" for paper notes, and the actions pinned at the bottom (Insert quote
 * ⌘↩ · Cite · Open in PDF). Esc or "‹ Notes" goes back to the cards.
 */
import { createResource, Show } from "solid-js";
import { IconButton } from "~/components";
import { ChevronLeft, PopOut } from "~/design/icons";
import { useScreenReady } from "~/shell/screens";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { canQuote, citeNote, insertQuote, openNoteInPdf } from "./actions";
import { NoteBody } from "./NoteBody";
import { noteDeps, quoteAttribution } from "./noteDeps";
import { createNoteHead } from "./noteHead";
import { PaperHighlights } from "./PaperHighlights";
import { createNoteSession } from "./session";
import { openNotesWindow } from "./window";
import s from "./PaneNote.module.css";

export type PaneNoteProps = {
  projectId: string;
  noteId: string;
  /** The chapter open in the editor ("Linked to line 24"). */
  file: string | null;
  onBack: () => void;
  onOpenNote: (id: string) => void;
};

export function PaneNote(props: PaneNoteProps) {
  const session = createNoteSession(() => ({ projectId: props.projectId, id: props.noteId }));
  const d = () => session.detail();
  const head = createNoteHead(d, () => props.file);
  const [attribution] = createResource(
    () => {
      const x = d();
      return x?.highlight && x.item.paper ? { x } : false;
    },
    ({ x }) => quoteAttribution(x, "attribution"),
  );
  const deps = noteDeps({
    projectId: () => props.projectId,
    selfTitle: () => d()?.item.title ?? "",
    openNote: (id) => props.onOpenNote(id),
  });

  useScreenReady(() => !!session.doc() && !head.loading());

  return (
    <div
      class={s.root}
      onKeyDown={(e) => {
        const x = d();
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && x && canQuote(x)) {
          e.preventDefault();
          void insertQuote(x);
        } else if (e.key === "Escape" && !(e.target as HTMLElement).closest(".cm-editor")) {
          e.preventDefault();
          void session.flush().then(props.onBack);
        }
      }}
    >
      <header class={s.header}>
        <button type="button" class={s.back} onClick={() => void session.flush().then(props.onBack)}>
          <ChevronLeft />
          {t("research.notes")}
        </button>
        <span class={s.grow} />
        <IconButton
          class={s.popout}
          variant="plain"
          label={t("research.openInNotesWindow")}
          icon={<PopOut />}
          onClick={() => void openNotesWindow(props.projectId, props.noteId)}
        />
      </header>
      <Show when={d()} fallback={<div class={s.scroll} />}>
        {(x) => (
          <>
            <div class={s.scroll}>
              <div class={s.head}>
                <span class={s.eyebrow}>{head.eyebrow()}</span>
                <h2 class={s.title}>{x().item.paper?.title ?? x().item.title}</h2>
                <span class={s.meta}>
                  <Show when={x().item.paper}>
                    <span class={s.key}>@{x().item.paper!.citekey}</span>
                    {" · "}
                  </Show>
                  {head.meta()}
                </span>
              </div>
              <NoteBody
                doc={session.doc()}
                projectId={() => props.projectId}
                variant="card"
                attribution={attribution() ?? null}
                placeholder={t("research.writeCiteWithLinkNotesWith")}
                onChange={(t) => session.edit(t)}
                extraKeys={[
                  {
                    key: "Escape",
                    run: (v) => {
                      v.contentDOM.blur();
                      return true;
                    },
                  },
                ]}
                completion={deps.completion}
                interactions={deps.interactions}
              />
              <Show when={x().item.kind === "paper" && x().item.paper}>
                {(p) => <PaperHighlights projectId={props.projectId} citekey={p().citekey} variant="pane" />}
              </Show>
            </div>
            <footer class={s.actions}>
              <Show when={canQuote(x())}>
                <button type="button" class={s.action} onClick={() => void insertQuote(x())}>
                  {head.anchorLine() ? `Insert quote at line ${head.anchorLine()}` : "Insert quote"}
                  <span class={s.kbd}>{KEY_LABELS.modEnter}</span>
                </button>
              </Show>
              <Show when={x().item.paper}>
                <button type="button" class={s.action} onClick={() => void citeNote(x())}>
                  {t("research.cite")}
                </button>
                <button type="button" class={s.action} onClick={() => openNoteInPdf(x())}>
                  {t("research.openInPDF")}
                </button>
              </Show>
            </footer>
          </>
        )}
      </Show>
    </div>
  );
}
