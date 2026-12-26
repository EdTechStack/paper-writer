import { t } from "~/i18n";
/**
 * The expanded 03B card body (rendered markdown, read-only) with the actions
 * "Insert quote ⌘↩ · Cite · Open in PDF" and "Show less ⌃" (Paper LAM-0).
 */
import { createResource, Show } from "solid-js";
import { ChevronUpTiny } from "~/design/icons";
import type { NoteDetail } from "~/ipc/client";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { canQuote, citeNote, insertQuote, openNoteInPdf } from "./actions";
import { NoteBody } from "./NoteBody";
import { quoteAttribution } from "./noteDeps";
import s from "./ExpandedNote.module.css";

export function ExpandedNote(props: { detail: NoteDetail; variant: "card"; onCollapse: () => void }) {
  const doc = () => ({
    key: `${props.detail.item.project_id}/${props.detail.item.id}`,
    body: props.detail.body.trimEnd(),
    rev: 0,
  });
  const [bar] = createResource(
    () => props.detail,
    (d) => quoteAttribution(d, "bar"),
  );
  return (
    <>
      <NoteBody doc={doc()} variant={props.variant} readOnly attribution={bar() ?? null} />
      <div class={s.actions}>
        <Show when={canQuote(props.detail)}>
          <button type="button" class={s.action} onClick={() => void insertQuote(props.detail)}>
            {t("research.insertQuote")} <span class={s.kbd}>{KEY_LABELS.modEnter}</span>
          </button>
        </Show>
        <Show when={props.detail.item.paper}>
          <button type="button" class={s.action} onClick={() => void citeNote(props.detail)}>
            {t("research.cite")}
          </button>
          <button type="button" class={s.action} onClick={() => openNoteInPdf(props.detail)}>
            {t("research.openInPDF")}
          </button>
        </Show>
        <span class={s.grow} />
        <button type="button" class={s.less} onClick={() => props.onCollapse()}>
          {t("research.showLess")} <ChevronUpTiny />
        </button>
      </div>
    </>
  );
}
