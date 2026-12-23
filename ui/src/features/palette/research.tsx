/**
 * Issue 3 ⌘K sections (00F): Papers, Highlights, Notes, Manuscript — rows and where
 * ↩ / ⌘↩ go. ↩: paper → reader, highlight → reader at its page, note → Notes view,
 * manuscript → editor at the line. ⌘↩ "open in the editor": the Manuscript with the
 * item beside it (Paper / Notes pane); manuscript lines open in the editor either way.
 */
import { Show } from "solid-js";
import { Dynamic } from "solid-js/web";
import { rememberSelection } from "~/features/notes/store";
import { openPaper } from "~/features/reader/api";
import { manuscriptApi, whenManuscript } from "~/features/write/manuscriptApi";
import type { PaneMode } from "~/features/write/model";
import { openInEditor } from "~/features/write/nav";
import type { PaletteExtra, PaletteItem } from "~/ipc/client";
import { router } from "~/shell/router";
import { Matched, paletteIcon } from "./Highlight";
import { registerPaletteSection, type PaletteRowProps, type RunOptions } from "./sections";
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import s from "./CommandPalette.module.css";

// ── Ids ─────────────────────────────────────────────────────────────────────

export type ResearchTarget =
  | { kind: "paper"; projectId: string; citekey: string }
  | { kind: "highlight"; projectId: string; citekey: string; highlightId: string }
  | { kind: "note"; projectId: string; noteId: string }
  | { kind: "manuscript"; projectId: string; path: string; line: number };

/** Parse `paper:<p>/<key>`, `highlight:<p>/<key>/<id>`, `note:<p>/<id>`, `manuscript:<p>/<file>:<line>`. */
export function parseTarget(id: string): ResearchTarget | null {
  const colon = id.indexOf(":");
  const kind = id.slice(0, colon);
  const rest = id.slice(colon + 1);
  const slash = rest.indexOf("/");
  if (colon < 0 || slash < 0) return null;
  const projectId = rest.slice(0, slash);
  const tail = rest.slice(slash + 1);
  switch (kind) {
    case "paper":
      return { kind, projectId, citekey: tail };
    case "highlight": {
      const i = tail.lastIndexOf("/");
      return i < 0 ? null : { kind, projectId, citekey: tail.slice(0, i), highlightId: tail.slice(i + 1) };
    }
    case "note":
      return { kind, projectId, noteId: tail };
    case "manuscript": {
      const i = tail.lastIndexOf(":");
      const line = Number(tail.slice(i + 1));
      return i < 0 || !Number.isFinite(line) ? null : { kind, projectId, path: tail.slice(0, i), line };
    }
    default:
      return null;
  }
}

// ── Opening ─────────────────────────────────────────────────────────────────

/** The Manuscript of `projectId` with `pane` beside the editor. */
async function manuscriptWith(projectId: string, pane: PaneMode) {
  const r = router.current();
  if (!(r.kind === "project" && r.projectId === projectId && r.view === "manuscript")) {
    router.navigate({ kind: "project", projectId, view: "manuscript" });
  }
  const api = manuscriptApi()?.projectId === projectId ? manuscriptApi() : await whenManuscript(projectId);
  api?.setPane(pane);
}

export function openTarget(item: PaletteItem, opts: RunOptions) {
  const t = parseTarget(item.id);
  if (!t) return;
  switch (t.kind) {
    case "paper":
      if (opts.inEditor) void manuscriptWith(t.projectId, "paper");
      else openPaper(t.projectId, t.citekey);
      break;
    case "highlight": {
      const page = item.extra?.kind === "quote" ? item.extra.page : undefined;
      if (opts.inEditor) void manuscriptWith(t.projectId, "paper");
      else openPaper(t.projectId, t.citekey, { page, highlightId: t.highlightId });
      break;
    }
    case "note":
      rememberSelection(`07A:${t.projectId}`, { projectId: t.projectId, id: t.noteId });
      if (opts.inEditor) void manuscriptWith(t.projectId, "notes");
      else router.navigate({ kind: "project", projectId: t.projectId, view: "notes" });
      break;
    case "manuscript":
      openInEditor({ path: t.path, line: t.line - 1, flash: true, center: true }, t.projectId);
      break;
  }
}

// ── Rows ────────────────────────────────────────────────────────────────────

function Icon(props: PaletteRowProps) {
  return (
    <span class={s.icon}>
      <Dynamic component={paletteIcon(props.item.icon)} size={18} />
    </span>
  );
}

function Trailing(props: PaletteRowProps) {
  return (
    <span class={s.trailing}>
      <Show when={props.selected}>
        <span class={s.enter}>{t("shell.palette.open", { enter: KEY_LABELS.enter })}</span>
      </Show>
    </span>
  );
}

function extra<K extends PaletteExtra["kind"]>(item: PaletteItem, kind: K) {
  const e = item.extra;
  return e && e.kind === kind ? (e as Extract<PaletteExtra, { kind: K }>) : null;
}

/** "Retrieval-Grounded Generation…" / "@abernathy2020selecting · Abernathy et al. 2020 · **granularity** in 4 highlights". */
export function PaperRow(props: PaletteRowProps) {
  const e = () => extra(props.item, "paper");
  return (
    <>
      <Icon {...props} />
      <span class={s.text}>
        <span class={s.titleStrong}>
          <Matched text={props.item.title} matches={props.item.matches} class={s.hit} />
        </span>
        <span class={s.metaLine}>
          <Show when={e()} fallback={<span class={s.meta}>{props.item.subtitle}</span>}>
            {(x) => (
              <>
                <span class={s.citekey}>@{x().citekey}</span>
                <span class={s.meta}>
                  · <Matched text={x().text} matches={x().matches} class={s.metaHit} />
                </span>
              </>
            )}
          </Show>
        </span>
      </span>
      <Trailing {...props} />
    </>
  );
}

/** Colored bar + serif quote with the match bold + "p. 4 · Abernathy et al. 2020". */
export function HighlightRow(props: PaletteRowProps) {
  const e = () => extra(props.item, "quote");
  return (
    <>
      <span class={s.barSlot}>
        <span class={s.bar} style={{ background: `var(--c-hl-${e()?.color ?? "yellow"}, var(--c-hl-yellow))` }} />
      </span>
      <span class={s.quoteText}>
        <span class={s.quote}>
          “<Matched text={e()?.text ?? props.item.title} matches={e()?.matches ?? []} class={s.quoteHit} />”
        </span>
        <span class={s.meta}>{props.item.subtitle}</span>
      </span>
      <Trailing {...props} />
    </>
  );
}

/** Note title + "…which **granularity** works better… · edited 2 d ago". */
export function NoteRow(props: PaletteRowProps) {
  const e = () => extra(props.item, "excerpt");
  return (
    <>
      <Icon {...props} />
      <span class={s.text}>
        <span class={s.titleStrong}>
          <Matched text={props.item.title} matches={props.item.matches} class={s.hit} />
        </span>
        <span class={s.meta}>
          <Show when={e()?.text}>
            <Matched text={e()!.text} matches={e()!.matches} class={s.metaHit} />
            {" · "}
          </Show>
          {props.item.subtitle}
        </span>
      </span>
      <Trailing {...props} />
    </>
  );
}

/** "03-retrieval.typ · line 16 · Chapter 3" + the code line, match in accent bold. */
export function ManuscriptRow(props: PaletteRowProps) {
  const e = () => extra(props.item, "code");
  return (
    <>
      <Icon {...props} />
      <span class={s.codeText}>
        <span class={s.metaLine}>
          <span class={s.titleStrong}>{props.item.title}</span>
          <span class={s.meta}>· {props.item.subtitle}</span>
        </span>
        <span class={s.code}>
          <Matched text={e()?.text ?? ""} matches={e()?.matches ?? []} class={s.codeHit} />
        </span>
      </span>
      <Trailing {...props} />
    </>
  );
}

registerPaletteSection({ id: "papers", label: "Papers", order: 20, Row: PaperRow, run: openTarget });
registerPaletteSection({ id: "highlights", label: "Highlights", order: 30, Row: HighlightRow, run: openTarget });
registerPaletteSection({ id: "notes", label: "Notes", order: 40, Row: NoteRow, run: openTarget });
registerPaletteSection({ id: "manuscript", label: "Manuscript", order: 50, Row: ManuscriptRow, run: openTarget });
