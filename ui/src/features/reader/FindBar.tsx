import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
/**
 * ⌘F find in PDF (issue §5.2): a glass bar at the top right of the column.
 * Typing searches (`reader_find`, debounced), ↩ / ⇧↩ step through matches
 * (outlined in accent on the pages), Esc closes.
 */
import { onCleanup, onMount, Show } from "solid-js";
import { ChevronDown, Close, Search } from "~/design/icons";
import { call, commands, type ReaderDoc } from "~/ipc/client";
import type { ReaderState } from "./state";
import s from "./Reader.module.css";

const DEBOUNCE_MS = 140;

/** "3 of 12" · "No matches" · "". */
export function findCount(q: string, hits: number, active: number, searching: boolean): string {
  if (!q.trim()) return "";
  if (searching && !hits) return "Searching…";
  if (!hits) return "No matches";
  return `${active + 1} of ${hits}`;
}

export function FindBar(props: {
  doc: ReaderDoc;
  state: ReaderState;
  /** B6: the owner animates the bar (y 12 → 0 + fade) and keeps it for the exit. */
  ref?: (el: HTMLElement) => void;
}) {
  const st = props.state;
  let input!: HTMLInputElement;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  onMount(() => {
    input.focus();
    input.select();
  });
  onCleanup(() => clearTimeout(timer));

  const search = (q: string) => {
    st.setFind((f) => ({ ...f, query: q, searching: !!q.trim() }));
    clearTimeout(timer);
    if (!q.trim()) {
      st.setFind((f) => ({ ...f, hits: [], active: 0, searching: false }));
      return;
    }
    timer = setTimeout(async () => {
      const mine = ++seq;
      const r = await call(commands.readerFind(props.doc.project_id, props.doc.sha, q));
      if (mine !== seq) return;
      const hits = r.ok ? r.data : [];
      // Start at the first match at or after the current page.
      const from = Math.max(0, hits.findIndex((h) => h.page >= st.page()));
      st.setFind((f) => ({ ...f, hits, active: from, searching: false }));
    }, DEBOUNCE_MS);
  };

  const step = (dir: 1 | -1) =>
    st.setFind((f) => (f.hits.length ? { ...f, active: (f.active + dir + f.hits.length) % f.hits.length } : f));
  const close = () => st.setFind({ open: false, query: "", hits: [], active: 0, searching: false });

  return (
    <div ref={(el) => props.ref?.(el)} class={s.find} role="search">
      <Search class={s.findIcon} />
      <input
        ref={input}
        class={s.findInput}
        placeholder={t("research.findInPaper")}
        aria-label={t("research.findInPaper")}
        value={st.find().query}
        onInput={(e) => search(e.currentTarget.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") {
            e.preventDefault();
            step(e.shiftKey ? -1 : 1);
          } else if (e.key === "Escape") {
            e.preventDefault();
            close();
          }
        }}
      />
      <span class={s.findCount}>{findCount(st.find().query, st.find().hits.length, st.find().active, st.find().searching)}</span>
      <Show when={st.find().hits.length > 1}>
        <button type="button" class={s.findStep} aria-label={t("research.previousMatch", { prevEnter: KEY_LABELS.shiftEnter })} onClick={() => step(-1)}>
          <ChevronDown style={{ transform: "rotate(180deg)" }} />
        </button>
        <button type="button" class={s.findStep} aria-label={t("research.nextMatch", { enter: KEY_LABELS.enter })} onClick={() => step(1)}>
          <ChevronDown />
        </button>
      </Show>
      <button type="button" class={s.findStep} aria-label={t("research.closeEsc")} onClick={close}>
        <Close />
      </button>
    </div>
  );
}
