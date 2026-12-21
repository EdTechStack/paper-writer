/**
 * 05F History — Notes: Notes-like list of the notes changed at this point
 * (Edited / New / Deleted, "Bring back" on a deleted note), the selected note
 * body with inline added/removed marks, and the change pill.
 */
import { createEffect, createResource, createSignal, For, on, onCleanup, Show } from "solid-js";
import { Button, Spinner } from "~/components";
import { cx } from "~/components/lib/overlay";
import bottom from "~/components/BottomBar.module.css";
import { NotesDoc, PillDown, PillUp, RestoreArrow } from "~/design/icons";
import { t, tn } from "~/i18n";
import type { HistoryEntry, NoteChangeDto } from "~/ipc/client";
import { isTextTarget } from "~/shell/actions";
import { api } from "./api";
import { CompareChips } from "./CompareChips";
import { fmt, notesSummary, pillWords, sideLabel, stepChange } from "./model";
import { inline, toBlocks, toLines, type Block, type Line, type Seg } from "./markdownDiff";
import s from "./NotesHistory.module.css";

export type NotesHistoryProps = {
  projectId: string;
  entries: readonly HistoryEntry[];
  base: HistoryEntry | null;
  target: HistoryEntry;
  now: Date;
  onPickBase: (entry: HistoryEntry) => void;
  onRestore: (entry: HistoryEntry, files: string[] | null) => void;
  onSettled?: (settled: boolean) => void;
};

export function NotesHistory(props: NotesHistoryProps) {
  const [selected, setSelected] = createSignal(0);
  const [current, setCurrent] = createSignal(1);
  let answer: HTMLDivElement | undefined;

  const pair = () => (props.base ? { base: props.base.id, target: props.target.id } : null);
  const [data] = createResource(pair, (p) => api().notesCompare(props.projectId, p.base, p.target));
  const dto = () => {
    const r = data();
    return r && r.ok ? r.data : null;
  };
  // 05F order: edited notes first (the selected one), then new, then deleted.
  const notes = (): NoteChangeDto[] => {
    const rank = (s: string) => (s === "modified" ? 0 : s === "added" ? 1 : 2);
    return [...(dto()?.notes ?? [])].sort((a, b) => rank(a.status) - rank(b.status));
  };
  const note = () => notes()[Math.min(selected(), Math.max(0, notes().length - 1))] ?? null;

  createEffect(
    on(pair, () => {
      setSelected(0);
      setCurrent(1);
      if (answer) answer.scrollTop = 0;
    }),
  );
  createEffect(() => props.onSettled?.(data() != null));

  const pick = (i: number) => {
    setSelected(i);
    setCurrent(i + 1);
    answer?.scrollTo?.({ top: 0 });
  };
  const restoreFiles = () => (note() ? [note()!.path] : null);
  const go = (delta: 1 | -1) => {
    const n = stepChange(current(), notes().length, delta);
    if (n) pick(n - 1);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || isTextTarget(e.target)) return;
    if (document.querySelector("[data-overlay-layer] [role=dialog]")) return;
    if (e.key === "j" || e.key === "J") go(1);
    else if (e.key === "k" || e.key === "K") go(-1);
    else return;
    e.preventDefault();
  };
  document.addEventListener("keydown", onKey);
  onCleanup(() => document.removeEventListener("keydown", onKey));

  return (
    <section class={s.pane} aria-label={t("history.notes.label")}>
      <div class={s.split}>
        <aside class={s.list} aria-label={t("history.notes.changedLabel")}>
          <CompareChips
            class={s.listChips}
            entries={props.entries}
            base={props.base}
            target={props.target}
            now={props.now}
            location={notesSummary(notes().length)}
            onPickBase={props.onPickBase}
          />
          <Show
            when={notes().length}
            fallback={
              <div class={s.emptyList}>
                <Show
                  when={data()?.ok === false}
                  fallback={
                    <Show when={data.loading}>
                      <Spinner size={18} />
                    </Show>
                  }
                >
                  <span>{data()?.ok === false ? t("history.notes.compareFailed") : t("history.notes.empty")}</span>
                </Show>
              </div>
            }
          >
            <div class={s.rows}>
              <For each={notes()}>
                {(n, i) => (
                  <div class={s.card} classList={{ [s.cardSelected!]: i() === selected() }}>
                    <button
                      type="button"
                      class={s.cardMain}
                      aria-current={i() === selected() ? "true" : undefined}
                      onClick={() => pick(i())}
                    >
                      <span class={s.cardHead}>
                        <span class={s.cardTitle}>{n.title}</span>
                        <span class={s.status} data-status={n.status}>
                          {statusLabel(n.status)}
                        </span>
                      </span>
                      <span class={s.snippet}>{snippet(n)}</span>
                      <Show when={n.paper_title}>
                        {(title) => (
                          <span class={s.paperRow}>
                            <NotesDoc />
                            <span class={s.paperBody}>
                              <span class={s.paperTitle}>{title()}</span>
                              <Show when={n.paper}>{(key) => <span class={s.cite}>@{key()}</span>}</Show>
                            </span>
                          </span>
                        )}
                      </Show>
                    </button>
                    <Show when={n.status === "removed"}>
                      <button
                        type="button"
                        class={s.bringBack}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (props.base) props.onRestore(props.base, [n.path]);
                        }}
                      >
                        <RestoreArrow size={11} /> {t("history.notes.bringBack")}
                      </button>
                    </Show>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </aside>

        <div class={s.main}>
          <div class={s.contentHead}>
            <Show when={props.base && props.base.id !== "now" ? props.base : null}>
              {(b) => (
                <Button variant="secondary" class={s.restore} onClick={() => props.onRestore(b(), restoreFiles())}>
                  <RestoreArrow size={12} /> {t("history.notes.restore", { label: sideLabel(b()) })}
                </Button>
              )}
            </Show>
          </div>
          <div ref={answer} class={s.canvas}>
            <Show
              when={note()}
              fallback={
                <div class={s.empty}>
                  <Show when={data()?.ok === false} fallback={<Show when={data.loading}><Spinner size={18} /></Show>}>
                    <span>{data()?.ok === false ? t("history.notes.compareFailed") : t("history.notes.empty")}</span>
                  </Show>
                </div>
              }
            >
              {(n) => (
                <article class={s.note} data-note={n().path}>
                  <div class={s.noteTop}>
                    {n().pinned ? `${t("history.notes.pinned")} ` : ""}
                    {n().edited_label}
                  </div>
                  <h2 class={s.title}>{n().title}</h2>
                  <Show when={n().paper_title}>
                    {(title) => (
                      <div class={s.sourceRow}>
                        <span class={s.sourceLabel}>{t("history.notes.source")}</span>
                        <div class={s.sourceBody}>
                          <div class={s.sourceTitle}>
                            {title()}
                            <Show when={n().paper_authors}>
                              <span class={s.sourceBy}>
                                · {n().paper_authors}
                                {n().paper_year ? ` ${n().paper_year}` : ""}
                                {n().paper_page != null ? `, p. ${n().paper_page! + 1}` : ""}
                              </span>
                            </Show>
                          </div>
                          <Show when={n().paper}>{(key) => <div class={s.cite}>@{key()}</div>}</Show>
                        </div>
                      </div>
                    )}
                  </Show>
                  <Show when={n().links}>
                    {(links) => (
                      <div class={s.sourceRow}>
                        <span class={s.sourceLabel}>{t("history.notes.usedIn")}</span>
                        <div class={s.sourceBody}>
                          <div class={s.sourceTitle}>
                            {tn("history.notes.links", links())}
                          </div>
                        </div>
                      </div>
                    )}
                  </Show>
                  <div class={s.hairline} />
                  <Show
                    when={toBlocks(toLines(n().spans)).length}
                    fallback={<pre class={s.plain}>{n().base_body || n().target_body}</pre>}
                  >
                    <For each={toBlocks(toLines(n().spans))}>{(b) => <BlockView block={b} />}</For>
                  </Show>
                </article>
              )}
            </Show>
          </div>
        </div>
      </div>

      <Show when={notes().length}>
        <div class={cx(bottom.bar, bottom.line, s.pill)} role="toolbar" aria-label={t("history.notes.changes")}>
          <Show when={pillWords(props.target.words_added, props.target.words_removed)}>
            {(w) => (
              <>
                <span class={s.pillAdded}>{w().added}</span>
                <Show when={w().removed}>
                  <span class={s.pillRemoved}>{w().removed}</span>
                </Show>
              </>
            )}
          </Show>
          <span class={s.pillDivider} />
          <span class={s.pillText}>{dto()!.summary}</span>
          <span class={s.pillDivider} />
          <span class={s.pillText}>
            {t("history.notes.changeOf", { current: Math.max(1, current()), total: fmt(notes().length) })}
          </span>
          <span class={s.pillNav}>
            <button type="button" class={s.pillButton} aria-label={t("history.notes.previousChange")} title={t("history.notes.previousChange")} onClick={() => go(-1)}>
              <PillUp />
            </button>
            <button type="button" class={s.pillButton} aria-label={t("history.notes.nextChange")} title={t("history.notes.nextChange")} onClick={() => go(1)}>
              <PillDown />
            </button>
          </span>
        </div>
      </Show>
    </section>
  );
}

function statusLabel(status: string): string {
  if (status === "added") return t("history.notes.status.new");
  if (status === "removed") return t("history.notes.status.deleted");
  return t("history.notes.status.edited");
}

function snippet(n: NoteChangeDto): string {
  const body = (n.target_body || n.base_body || "")
    .replace(/^---[\s\S]*?---\s*/, "")
    .replace(/[#>*_`[\]-]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  return body.length > 150 ? `${body.slice(0, 150)}…` : body;
}

function BlockView(props: { block: Block }) {
  const b = () => props.block;
  return (
    <Show when={b().kind !== "rule"} fallback={<div class={s.rule} />}>
      <div class={s.block} classList={{ [s.blockNew!]: b().isNew }}>
        <Show when={b().isNew}>
          <span class={s.newTag}>{t("history.notes.newTag")}</span>
        </Show>
        <Show
          when={b().kind === "quote"}
          fallback={
            <Show
              when={b().kind === "bullet" || b().kind === "task"}
              fallback={<BlockText tag={b().kind === "heading" ? (b().level === 1 ? "h1" : "h2") : "div"} block={b()} />}
            >
              <div class={s.item}>
                <span class={s.marker}>{b().kind === "task" ? (b().checked ? "☑" : "☐") : "•"}</span>
                <BlockText tag="div" block={b()} strip={b().kind === "task" ? 6 : 2} />
              </div>
            </Show>
          }
        >
          <blockquote class={s.quote}>
            <BlockText tag="div" block={b()} strip={2} />
          </blockquote>
        </Show>
      </div>
    </Show>
  );
}

function BlockText(props: { tag: "div" | "h1" | "h2" | "h3"; block: Block; strip?: number }) {
  const first = () => props.block.lines[0]!;
  return (
    <div class={s[props.tag] ?? s.para}>
      <LineView line={first()} strip={props.strip ?? headingStrip(first())} />
      <For each={props.block.lines.slice(1)}>
        {(l) => (
          <>
            <br />
            <LineView line={l} />
          </>
        )}
      </For>
    </div>
  );
}

function LineView(props: { line: Line; strip?: number }) {
  const segs = () => stripPrefix(props.line.segs, props.strip ?? 0);
  return <For each={segs()}>{(seg) => <SegView seg={seg} />}</For>;
}

function SegView(props: { seg: Seg }) {
  const cls = () => (props.seg.kind === "insert" ? s.ins : props.seg.kind === "delete" ? s.del : undefined);
  return (
    <span class={cls()}>
      <For each={inline(props.seg.text)}>
        {(tok) => <span class={s[tok.kind] ?? undefined}>{tok.kind === "link" ? `[[${tok.target}]]` : tok.text}</span>}
      </For>
    </span>
  );
}

function visible(line: Line): string {
  return line.segs.filter((s) => s.kind !== "delete").map((s) => s.text).join("");
}

function headingStrip(line: Line): number {
  const m = /^(#{1,6})\s/.exec(visible(line));
  return m ? m[0].length : 0;
}

/** Remove `n` target characters (markers) from the start, keeping segment kinds. */
function stripPrefix(segs: readonly Seg[], n: number): Seg[] {
  let left = n;
  const out: Seg[] = [];
  for (const seg of segs) {
    if (left <= 0) {
      out.push(seg);
      continue;
    }
    if (seg.kind === "delete") {
      out.push(seg);
      continue;
    }
    const take = Math.min(left, seg.text.length);
    left -= take;
    if (take < seg.text.length) out.push({ kind: seg.kind, text: seg.text.slice(take) });
  }
  return out;
}
