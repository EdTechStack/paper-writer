import { t } from "~/i18n";
/**
 * Library inspector (01A/01B/01E/01G, 00G): rendered first page, title, key,
 * byline, CITE KEY / COLLECTION (PROJECTS on All Papers) / PAGES / VERSIONS,
 * Highlights (or the generated BibTeX for fresh imports, 01B), and the
 * right-aligned "Open Paper" (All Papers: "Add to project…" + "Open Paper").
 */
import { createSignal, For, onCleanup, Show } from "solid-js";
import { Button, cx, toast } from "~/components";
import { Check } from "~/design/icons";
import { move, setInstant, Swap } from "~/design/motion";
import type { HighlightDto, PaperDetail } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { now } from "~/shell/stores";
import { choosePdfFile } from "~/features/reader/missingPdf";
import { highlightColor, projectLabel } from "./Cells";
import type { Library } from "./controller";
import { Copy } from "./icons";
import { authorsLong, bibTokens, pagesLabel, venueYear, versionsLabel, type AllPapersRow } from "./model";
import { bumpTick, collections, isShownAsNew } from "./store";
import s from "./Inspector.module.css";

export type InspectorProps = {
  lib: Library;
  onOpen: (row: AllPapersRow) => void;
  onAddToProject: (anchor: HTMLElement) => void;
};

/** Quote text with the leading/trailing ellipsis the designs show for partial sentences. */
export function quoteDisplay(text: string): string {
  const t = text.trim();
  const lead = /^[a-z(,;]/.test(t) ? "…" : "";
  const tail = /[.!?)”"]$/.test(t) ? "" : "…";
  return `“${lead}${t}${tail}”`;
}

export function Inspector(props: InspectorProps) {
  const lib = props.lib;
  const row = () => lib.focusRow();
  const d = () => {
    const x = lib.detail();
    const r = row();
    return x && r && x.row.citekey === r.citekey && x.row.project_id === r.project_id ? x : null;
  };

  /** 01S: attach a PDF to a paper that has none, then refresh the list and detail. */
  const attachPdf = async () => {
    const r = row();
    if (!r) return;
    const outcome = await choosePdfFile(r.project_id, r.citekey);
    if (outcome === "saved") {
      bumpTick(r.project_id);
    } else if (outcome === "failed") {
      toast.show({ title: t("library.attachFailed"), tone: "error" });
    }
  };

  const [copied, setCopied] = createSignal(false);
  let copyGlyph: HTMLSpanElement | undefined;
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(copiedTimer));
  const copyKey = async (key: string) => {
    try {
      await navigator.clipboard.writeText(key);
      toast.show({ title: `Copied @${key}`, tone: "success", duration: 2500 });
      // D2: the copy glyph swaps to a check once on the causal click.
      setCopied(true);
      if (copyGlyph) {
        setInstant(copyGlyph, { scale: 0.85 });
        move(copyGlyph, { scale: 1 }, "snappy");
      }
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => setCopied(false), 1200);
    } catch {
      toast.show({ title: "Couldn’t copy to the clipboard", tone: "error" });
    }
  };

  const collectionOf = (detail: PaperDetail) => {
    const list = collections[detail.row.project_id] ?? [];
    const own = detail.collections.map((id) => list.find((c) => c.id === id)).filter((c) => !!c);
    return own;
  };

  return (
    <aside class={s.inspector} aria-label={t("research.paperDetails")}>
      <Show when={row()}>
        {(r) => (
          <Swap key={`${r().project_id}:${r().citekey}`} class={s.swap}>
            {() => (
            <div class={s.body}>
            <div class={s.preview}>
              <div class={s.page}>
                <Show
                  when={r().thumb_url}
                  fallback={
                    <div class={s.typo}>
                      <div class={s.typoTitle}>{r().title}</div>
                      <div class={s.typoAuthors}>{d() ? authorsLong(d()!.authors, 6) : r().authors_short}</div>
                      <Show when={d()?.abstract_text}>
                        <div class={s.typoHead}>{t("research.abstract")}</div>
                        <div class={s.typoBody}>{d()!.abstract_text}</div>
                      </Show>
                    </div>
                  }
                >
                  <img class={s.thumb} src={rewriteSchemeUrl(r().thumb_url!)} alt="" draggable={false} />
                </Show>
              </div>
            </div>

            <div class={s.heading}>
              <div class={s.title}>{r().title}</div>
              <div class={s.key}>@{r().citekey}</div>
              <div class={s.byline}>
                {d() ? authorsLong(d()!.authors) : r().authors_short}
                <Show when={venueYear(r().venue, r().year)}>{(vy) => <> — {vy()}</>}</Show>
              </div>
            </div>

            <div class={s.meta}>
              <div class={s.metaRow}>
                <span class={s.metaKey}>{t("research.citeKey")}</span>
                <span class={cx(s.metaValue, s.metaKeyValue)}>@{r().citekey}</span>
                <button type="button" class={s.copy} aria-label={t("research.copyCiteKey")} title={t("research.copyCiteKey")} onClick={() => void copyKey(r().citekey)}>
                  <span ref={copyGlyph} class={s.copyGlyph}>
                    <Show when={copied()} fallback={<Copy />}>
                      <Check size={12} />
                    </Show>
                  </span>
                </button>
              </div>
              <Show
                when={!lib.across()}
                fallback={
                  <div class={s.metaRow}>
                    <span class={s.metaKey}>{t("research.projects")}</span>
                    <span class={s.metaValue}>{[r().project_id, ...r().other_projects].map((id) => projectLabel(id, r().project_title)).join(" · ")}</span>
                  </div>
                }
              >
                <div class={s.metaRow}>
                  <span class={s.metaKey}>{t("research.collection")}</span>
                  <span class={s.metaValue}>
                    <Show when={d() && collectionOf(d()!).length} fallback={<span class={s.muted}>{t("research.none")}</span>}>
                      <For each={collectionOf(d()!).slice(0, 2)}>
                        {(c) => (
                          <span class={s.collection}>
                            <span class={cx(s.dot, c!.queue && s.ring)} style={c!.queue ? undefined : { background: c!.color ?? "var(--c-accent)" }} />
                            {c!.name}
                          </span>
                        )}
                      </For>
                      <Show when={collectionOf(d()!).length > 2}>
                        <span class={s.muted}>+{collectionOf(d()!).length - 2}</span>
                      </Show>
                    </Show>
                  </span>
                </div>
              </Show>
              <div class={s.metaRow}>
                <span class={s.metaKey}>{t("research.pages")}</span>
                <span class={s.metaValue}>{pagesLabel(d()?.page_count, r().added, now())}</span>
              </div>
              <Show
                when={!d() || d()!.attachments.length > 0}
                fallback={
                  <div class={cx(s.metaRow, s.metaLast)}>
                    <span class={s.metaKey}>{t("research.pDF")}</span>
                    <span class={s.metaValue}>
                      <span class={s.muted}>{t("library.noPdfYet")}</span>
                      {" · "}
                      <button type="button" class={s.inlineLink} onClick={() => void attachPdf()}>
                        {t("library.attachPdf")}
                      </button>
                    </span>
                  </div>
                }
              >
                <div class={cx(s.metaRow, s.metaLast)}>
                  <span class={s.metaKey}>{t("research.versions")}</span>
                  <span class={s.metaValue}>{d() ? versionsLabel(d()!.attachments) : ""}</span>
                </div>
              </Show>
            </div>

            <Show
              when={d() && (d()!.fresh || isShownAsNew(d()!.row.project_id, d()!.row.citekey))}
              fallback={
                <div class={s.section}>
                  <div class={s.sectionHead}>
                    <span class={s.sectionTitle}>{t("research.highlights")}</span>
                    <span class={s.sectionMeta}>
                      {r().highlight_count}
                      <Show when={r().note_count}> · {r().note_count} {r().note_count === 1 ? "note" : "notes"}</Show>
                    </span>
                  </div>
                  <Show when={d()?.highlights.length} fallback={<div class={s.empty}>{d() ? "No highlights yet." : ""}</div>}>
                    <For each={d()!.highlights.slice(0, 3)}>{(h) => <Quote h={h} />}</For>
                  </Show>
                </div>
              }
            >
              <div class={s.section}>
                <div class={s.sectionHead}>
                  <span class={s.sectionTitle}>{t("research.bibTeX")}</span>
                  <span class={s.sectionMeta}>
                    {t("research.generated")}{" "}
                    <button type="button" class={s.inlineLink} onClick={() => void copyBib(d()!.bibtex)}>
                      {t("research.copy")}
                    </button>
                  </span>
                </div>
                <pre class={s.bib}>
                  <For each={bibTokens(d()!.bibtex.trim())}>
                    {(t) => <span class={t.kind === "key" ? s.bibKey : t.kind === "punct" ? s.bibPunct : undefined}>{t.text}</span>}
                  </For>
                </pre>
              </div>
            </Show>

            <div class={s.actions}>
              <Show when={lib.across()}>
                <Button variant="secondary" onClick={(e) => props.onAddToProject(e.currentTarget)}>
                  {t("research.addToProject")}
                </Button>
              </Show>
              {/* 01A: secondary (the toolbar "+" is the screen's primary); 00G: primary next to "Add to project…". */}
              <Button variant={lib.across() ? "primary" : "secondary"} onClick={() => props.onOpen(r())}>
                {t("research.openPaper")}
              </Button>
            </div>
            </div>
            )}
          </Swap>
        )}
      </Show>
    </aside>
  );
}

async function copyBib(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast.show({ title: "Copied BibTeX", tone: "success", duration: 2500 });
  } catch {
    toast.show({ title: "Couldn’t copy to the clipboard", tone: "error" });
  }
}

function Quote(props: { h: HighlightDto }) {
  return (
    <div class={s.quote}>
      <span class={s.quoteBar} style={{ background: highlightColor(props.h.color) }} />
      <div class={s.quoteBody}>
        <div class={s.quoteText}>{quoteDisplay(props.h.text)}</div>
        <Show when={props.h.note}>
          <div class={s.note}>{t("research.note2")} {props.h.note}</div>
        </Show>
      </div>
    </div>
  );
}
