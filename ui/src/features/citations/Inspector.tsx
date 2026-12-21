import { t } from "~/i18n";
/**
 * 08A inspector (Paper "Studio Pane", 360 wide): entry header, health fixes,
 * IN YOUR BIBLIOGRAPHY (IEEE | APA in Libertinus 15/22, hanging indent, italic
 * venue), USED IN (clickable → editor line; notes → Notes view), BIBTEX
 * (syntax-colored, Copy), Open Paper / Edit Entry.
 */
import { createSignal, For, lazy, onCleanup, Show } from "solid-js";
import { Button, SegmentedControl, toast } from "~/components";
import { cx } from "~/components/lib/overlay";
import { Check, CopyBib } from "~/design/icons";
import { move, setInstant, Swap } from "~/design/motion";
import { rememberSelection } from "~/features/notes/store";
import type { CitationDetail, CitationIssue, CitationRow, CiteStyle, StyledRun } from "~/ipc/client";
import { router } from "~/shell/router";
import { openAddPaper } from "../research/addPaperRequest";
import { addToLibrary, applyFixKey, fetchFromCrossref, FIX_LABEL, openUsage } from "./fixes";
import { bibTokens, citationCount, rowMeta, splitUsage } from "./model";
import { createCitationDetail } from "./store";
import s from "./Inspector.module.css";

const EditEntrySheet = lazy(() => import("./EditEntrySheet").then((m) => ({ default: m.EditEntrySheet })));

const [style, setStyle] = createSignal<CiteStyle>("ieee");
export { setStyle as setInspectorStyle };

/** IEEE output starts with its label "[14] ": shown in its own column (hanging indent). */
export function splitLabel(runs: readonly StyledRun[]): { label: string | null; runs: StyledRun[] } {
  const first = runs[0];
  const m = first ? /^\s*(\[[^\]]+\])\s*/.exec(first.text) : null;
  if (!first || !m) return { label: null, runs: [...runs] };
  const rest = first.text.slice(m[0].length);
  return { label: m[1]!, runs: rest ? [{ ...first, text: rest }, ...runs.slice(1)] : runs.slice(1) };
}

export function CitationInspector(props: {
  projectId: string;
  citekey: string | null;
  row: CitationRow | null;
  editing: string | null;
  onEdit: (key: string) => void;
  onCloseEdit: () => void;
}) {
  const detail = createCitationDetail(
    () => props.projectId,
    () => props.citekey,
    style,
  );
  // Keep the previous entry on screen while the next one loads (no flash).
  const shown = (): CitationDetail | null => detail.latest ?? null;
  const row = () => (shown()?.row.citekey === props.citekey ? shown()!.row : props.row);

  return (
    <aside class={s.pane} aria-label={t("research.reference")}>
      <Show when={props.citekey ? row() : null} fallback={<div class={s.empty}>{t("research.selectAReference")}</div>}>
        {(r) => (
          // C1: only the inspector's content changes; the pane itself stays, so no slide.
          <Swap key={props.citekey} class={s.swap}>
            {() => (
            <div class={s.body}>
              <Header row={r()} detail={shown()} />
              <Issues projectId={props.projectId} row={r()} onEdit={() => props.onEdit(r().citekey)} />
              <Show when={r().in_library || r().title}>
                <Bibliography detail={shown()} row={r()} />
              </Show>
              <UsedIn detail={shown()} row={r()} projectId={props.projectId} />
              <Show when={shown()?.bibtex}>{(b) => <BibtexBlock text={b()} />}</Show>
              <div class={s.actions}>
                <Button
                  variant="primary"
                  size={30}
                  class={s.action}
                  disabled={!r().in_library}
                  onClick={() =>
                    router.navigate({ kind: "reader", projectId: props.projectId, citekey: r().citekey, mode: "paper" })
                  }
                >
                  {t("research.openPaper")}
                </Button>
                <Button
                  variant="secondary"
                  size={30}
                  class={s.action}
                  disabled={!r().title}
                  onClick={() => props.onEdit(r().citekey)}
                >
                  {t("research.editEntry")}
                </Button>
              </div>
            </div>
            )}
          </Swap>
        )}
      </Show>
      <Show when={props.editing}>
        {(key) => <EditEntrySheet projectId={props.projectId} citekey={key()} onClose={props.onCloseEdit} />}
      </Show>
    </aside>
  );
}

function Header(props: { row: CitationRow; detail: CitationDetail | null }) {
  const authors = () => {
    const d = props.detail;
    if (!d || d.row.citekey !== props.row.citekey || !d.authors.length) return rowMeta(props.row);
    const fam = d.authors.map((a) => a.family).filter(Boolean);
    const names = fam.length > 3 ? `${fam.slice(0, 3).join(", ")}, et al.` : fam.join(", ");
    const venueYear = [props.row.venue, props.row.year].filter((x) => x != null && x !== "").join(" ");
    return [names, venueYear].filter(Boolean).join(" · ");
  };
  return (
    <div class={s.header}>
      <div class={s.title}>{props.row.title || "No entry with this key"}</div>
      <div class={cx(s.key, props.row.title ? null : s.keyBroken)}>@{props.row.citekey}</div>
      <Show when={authors()}>
        <div class={s.authors}>{authors()}</div>
      </Show>
    </div>
  );
}

/** Health block (only when the entry has issues): label, message, one-click fix. */
function Issues(props: { projectId: string; row: CitationRow; onEdit: () => void }) {
  const fix = (i: CitationIssue) => {
    const key = props.row.citekey;
    switch (i.fix) {
      case "fix-key":
        if (i.suggestion) void applyFixKey(props.projectId, key, i.suggestion);
        return;
      case "fetch-crossref":
        void fetchFromCrossref(props.projectId, key);
        return;
      case "add-to-library":
        void addToLibrary(props.projectId, key);
        return;
      case "merge":
        props.onEdit();
        return;
    }
  };
  return (
    <Show when={props.row.issues.length}>
      <div class={s.issues}>
        <For each={props.row.issues}>
          {(i) => (
            <div class={s.issue}>
              <div class={s.issueLine}>
                <span class={cx(s.dot, i.severity === "error" ? s.dotError : s.dotWarning)} aria-hidden="true" />
                <span class={i.severity === "error" ? s.issueError : s.issueWarning}>{i.label}</span>
                <Show when={i.kind === "key-not-found" && i.suggestion}>
                  <span class={s.sep}>·</span>
                  <button type="button" class={s.fix} onClick={() => fix(i)}>
                    {t("research.didYouMean")} {i.suggestion}?
                  </button>
                </Show>
                <Show when={i.kind !== "key-not-found" && i.fix}>
                  {(f) => (
                    <>
                      <span class={s.sep}>·</span>
                      <button type="button" class={s.fix} onClick={() => fix(i)}>
                        {FIX_LABEL[f()]}
                      </button>
                    </>
                  )}
                </Show>
                <Show when={i.kind === "key-not-found"}>
                  <span class={s.sep}>·</span>
                  <button
                    type="button"
                    class={s.fix}
                    onClick={() => openAddPaper({ projectId: props.projectId, citekey: props.row.citekey })}
                  >
                    {t("research.addToRefsBib")}
                  </button>
                </Show>
              </div>
              <Show when={i.message}>
                <div class={s.issueMessage}>{i.message}</div>
              </Show>
            </div>
          )}
        </For>
      </div>
    </Show>
  );
}

function Bibliography(props: { detail: CitationDetail | null; row: CitationRow }) {
  const parts = () => {
    const d = props.detail;
    if (!d || d.row.citekey !== props.row.citekey) return null;
    return splitLabel(d.formatted);
  };
  return (
    <>
      <div class={s.styleRow}>
        <div class={s.eyebrow}>{t("research.inYourBibliography")}</div>
        <SegmentedControl
          variant="mini"
          label={t("research.citationStyle")}
          value={style()}
          onChange={setStyle}
          options={[
            { value: "ieee", label: "IEEE" },
            { value: "apa", label: "APA" },
          ]}
        />
      </div>
      <div class={s.formatted}>
        <Show when={parts()} fallback={<div class={s.formattedPending}>{t("research.formatting")}</div>}>
          {(p) => (
            <>
              <Show when={p().label}>
                <div class={s.refLabel}>{p().label}</div>
              </Show>
              <div class={cx(s.refText, !p().label && s.hanging)}>
                <For each={p().runs}>
                  {(run) => (
                    <span class={cx(run.italic && s.italic, run.bold && s.bold)}>{run.text}</span>
                  )}
                </For>
              </div>
            </>
          )}
        </Show>
      </div>
    </>
  );
}

function UsedIn(props: { detail: CitationDetail | null; row: CitationRow; projectId: string }) {
  const d = () => (props.detail?.row.citekey === props.row.citekey ? props.detail : null);
  const usages = () => d()?.used_in ?? [];
  const notes = () => d()?.notes ?? [];
  const openNote = (id: string) => {
    rememberSelection(`07A:${props.projectId}`, { projectId: props.projectId, id });
    router.navigate({ kind: "project", projectId: props.projectId, view: "notes" });
  };
  return (
    <Show when={usages().length || notes().length}>
      <div class={s.usedIn}>
        <div class={s.usedHead}>
          <div class={s.eyebrow}>{t("research.usedIn")}</div>
          <div class={s.usedCount}>{citationCount(usages().length)}</div>
        </div>
        <For each={usages()}>
          {(u) => {
            const parts = splitUsage(u);
            return (
              <button type="button" class={s.usedRow} onClick={() => openUsage(u)} title={`${u.file} · line ${u.line}`}>
                <span class={s.usedNum}>{parts.number}</span>
                <span class={cx(s.usedTitle, u.lost && s.usedLost)}>{parts.title}</span>
                <span class={s.usedLine}>{t("research.l")} {u.line}</span>
              </button>
            );
          }}
        </For>
        <For each={notes()}>
          {(n) => (
            <button type="button" class={s.usedRow} onClick={() => openNote(n.id)}>
              <span class={s.usedNote}>{t("research.note")}</span>
              <span class={s.usedTitle}>{n.title}</span>
              <span class={s.usedOpen}>{t("research.open")}</span>
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

function BibtexBlock(props: { text: string }) {
  const [copied, setCopied] = createSignal(false);
  let glyph!: HTMLSpanElement;
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  const copy = async () => {
    await navigator.clipboard.writeText(props.text.trim() + "\n");
    toast.show({ title: "Copied BibTeX" });
    // D2: the icon swaps once on the causal click, scaling 0.85 → 1.
    setCopied(true);
    setInstant(glyph, { scale: 0.85 });
    move(glyph, { scale: 1 }, "snappy");
    clearTimeout(timer);
    timer = setTimeout(() => setCopied(false), 1200);
  };
  return (
    <div class={s.bibtex}>
      <div class={s.bibHead}>
        <div class={s.eyebrow}>{t("research.bibTeX")}</div>
        <button type="button" class={s.copy} onClick={() => void copy()}>
          <span ref={glyph} class={s.copyGlyph}>
            <Show when={copied()} fallback={<CopyBib size={13} />}>
              <Check size={13} />
            </Show>
          </span>
          {copied() ? "Copied" : t("research.copy")}
        </button>
      </div>
      <pre class={s.code} tabIndex={0} aria-label={t("research.bibTeX")}>
        <For each={bibTokens(props.text.trim())}>
          {(t) => (
            <span class={t.kind === "type" ? s.tType : t.kind === "key" ? s.tKey : t.kind === "number" ? s.tNum : undefined}>
              {t.text}
            </span>
          )}
        </For>
      </pre>
    </div>
  );
}
