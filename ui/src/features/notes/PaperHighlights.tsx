import { t } from "~/i18n";
/**
 * §B5: "Highlights & margin notes · N" below a paper note (07A Paper 138E-0,
 * 03D 139E-0, 03J inside 14JJ-0): 02B item style (color bar, serif quote,
 * margin note + `@keys`, "p. N ↗"), 3 shown + "Show N more", "Open in
 * Reader →". Read-only; clicking a row opens the reader at that highlight.
 */
import { createMemo, createResource, createSignal, For, onCleanup, Show } from "solid-js";
import { cx } from "~/components";
import { call, commands, events, inTauri } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { pageLabel } from "./model";
import { HIGHLIGHT_BAR, openPaper } from "./noteDeps";
import { HIGHLIGHTS_SHOWN, highlightRows } from "./highlightRows";
import s from "./PaperHighlights.module.css";

export type PaperHighlightsProps = {
  projectId: string;
  citekey: string;
  /** 07A note (serif 16/24, page column 56) · 03D window (same, tighter top) · 03J pane (15/22, 44). */
  variant: "note" | "window" | "pane";
  class?: string;
};

export function PaperHighlights(props: PaperHighlightsProps) {
  const [rev, setRev] = createSignal(0);
  if (inTauri) {
    const off = events.libraryChanged.listen((e) => {
      if (e.payload.project_id === props.projectId && (!e.payload.citekeys.length || e.payload.citekeys.includes(props.citekey)))
        setRev((r) => r + 1);
    });
    onCleanup(() => void off.then((u) => u()));
  }
  const [list] = createResource(
    () => ({ pid: props.projectId, key: props.citekey, rev: rev() }),
    async ({ pid, key }) => {
      const r = await call(commands.highlightsList(pid, key));
      return r.ok ? r.data : [];
    },
  );
  useScreenReady(() => list.state === "ready" || list.state === "errored");
  const rows = createMemo(() => highlightRows(list() ?? []));
  const [expanded, setExpanded] = createSignal(false);
  // The pane (03J) lists them all; the Notes view and window show 3 + "Show N more".
  const shown = () => (expanded() || props.variant === "pane" ? rows() : rows().slice(0, HIGHLIGHTS_SHOWN));
  const more = () => rows().length - HIGHLIGHTS_SHOWN;

  return (
    <Show when={rows().length}>
      <section class={cx(s.section, s[props.variant], props.class)} aria-label={t("research.highlightsAndMarginNotes")}>
        <header class={s.head}>
          <div class={s.titleGroup}>
            <span class={s.title}>{t("research.highlightsAmpMarginNotes")}</span>
            <span class={s.count}>· {rows().length}</span>
          </div>
          <button type="button" class={s.link} onClick={() => openPaper(props.projectId, props.citekey)}>
            {t("research.openInReader")}
          </button>
        </header>
        <For each={shown()}>
          {(r) => (
            <div
              role="button"
              tabIndex={0}
              class={s.row}
              title={`Open in the reader at ${pageLabel(r.page)}`}
              onClick={() => openPaper(props.projectId, props.citekey, { page: r.page, highlightId: r.id })}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  openPaper(props.projectId, props.citekey, { page: r.page, highlightId: r.id });
                }
              }}
            >
              <span class={s.bar} style={{ background: HIGHLIGHT_BAR[r.color] }} />
              <span class={s.content}>
                <Show when={r.quote}>
                  <span class={s.quote}>{r.quote}</span>
                </Show>
                <Show when={r.note || r.cites.length}>
                  <span class={s.noteLine}>
                    <Show when={r.note}>
                      <span class={s.note}>{r.note}</span>
                    </Show>
                    <For each={r.cites}>{(k) => <span class={s.cite}>@{k}</span>}</For>
                  </span>
                </Show>
              </span>
              <span class={s.page}>
                <span class={s.pageLabel}>{pageLabel(r.page)} ↗</span>
              </span>
            </div>
          )}
        </For>
        <Show when={more() > 0 && props.variant !== "pane"}>
          <div class={s.moreRow}>
            <button type="button" class={s.link} onClick={() => setExpanded((e) => !e)}>
              {expanded() ? "Show less" : `Show ${more()} more`}
            </button>
          </div>
        </Show>
      </section>
    </Show>
  );
}
