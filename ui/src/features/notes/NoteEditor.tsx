import { t } from "~/i18n";
import { KEY_LABELS, SHORTCUTS } from "~/shell/shortcuts";
/**
 * The note editor pane (07A JRE-0, 07B QNU-0, 00H YKI-0): toolbar band with the
 * "1 of 2 matches ⌃ ⌄" pill (07B) and the tool group [Pin | Copy link | ⋯],
 * then a 680 column: meta "Pinned · edited 2h ago", title 30/36, Source / Used
 * in rows, hairline, the live-preview body, LINKED FROM, and the format bar
 * with "● Saved".
 */
import type { EditorView } from "@codemirror/view";
import { createEffect, createMemo, createResource, createSignal, For, on, Show } from "solid-js";
import { Button, cx, MenuPopover, ToolbarGroup, toast, type MenuEntry } from "~/components";
import { ChevronDownSmall, ChevronUpSmall, Create, LinkChain, MoreDots, Pin } from "~/design/icons";
import { move, setInstant } from "~/design/motion";
import { editorNav } from "~/features/write/seams";
import { call, commands, type Backlink, type NoteDetail, type NoteKind } from "~/ipc/client";
import { now, projectById, projects } from "~/shell/stores";
import { gotoMatch } from "./editor/search";
import { FormatBar } from "./FormatBar";
import { NoteBody } from "./NoteBody";
import { PaperHighlights } from "./PaperHighlights";
import { editedLabel, findMatches, projectLabel, sourceDetail, usageLabel, wikiLink } from "./model";
import { noteDeps, quoteAttribution } from "./noteDeps";
import type { NoteSession } from "./session";

const newNoteLabel = () => {
  const key = SHORTCUTS["note.new"];
  const text = t("research.newNote");
  return key ? `${text} ${key}` : text;
};
import { deleteNote } from "./store";
import { openNotesWindow } from "./window";
import s from "./NoteEditor.module.css";

export type NoteEditorApi = {
  nextMatch: () => void;
  prevMatch: () => void;
  focusTitle: (select?: boolean) => void;
  view: () => EditorView | undefined;
};

export type NoteEditorProps = {
  session: NoteSession;
  /** 07B: highlight these words in the body; the match pill appears. */
  search?: string;
  /** 00H: "Master's Thesis · Pinned · edited 2h ago". */
  showProject?: boolean;
  /** "+ New Note" in the pane toolbar. */
  onNew: () => void;
  /** Select another note (LINKED FROM, ⌘-click on [[links]]). */
  onOpenNote: (projectId: string, id: string) => void;
  /** The note was deleted or moved away. */
  onGone: (id: string) => void;
  api?: (api: NoteEditorApi) => void;
};

const KIND_ITEMS: Array<{ kind: NoteKind; label: string }> = [
  { kind: "general", label: "Note" },
  { kind: "idea", label: "Idea" },
  { kind: "supervisor", label: "Supervisor" },
  { kind: "paper", label: "Paper note" },
];

function baseName(path: string) {
  return path.split("/").pop() ?? path;
}

export function NoteEditor(props: NoteEditorProps) {
  const d = () => props.session.detail();
  const pid = () => d()?.item.project_id ?? "";
  const [view, setView] = createSignal<EditorView>();
  const [text, setText] = createSignal("");
  const [current, setCurrent] = createSignal(0);
  const [menuOpen, setMenuOpen] = createSignal(false);
  let moreBtn: HTMLButtonElement | undefined;
  let pinBtn: HTMLButtonElement | undefined;
  let titleEl: HTMLTextAreaElement | undefined;

  createEffect(
    on(
      () => props.session.doc(),
      (doc) => setText(doc?.body ?? ""),
    ),
  );
  const matches = createMemo(() => (props.search?.trim() ? findMatches(text(), props.search) : []));
  createEffect(
    on(
      () => props.search,
      () => setCurrent(0),
    ),
  );

  const go = (delta: number) => {
    const n = matches().length;
    const v = view();
    if (!n || !v) return;
    const next = (((current() + delta) % n) + n) % n;
    setCurrent(next);
    gotoMatch(v, next);
  };

  props.api?.({
    nextMatch: () => go(1),
    prevMatch: () => go(-1),
    focusTitle: (select) => {
      titleEl?.focus();
      if (select) titleEl?.select();
    },
    view,
  });

  // ── Highlight attribution (bar color from the highlight) ─────────────────
  const [attribution] = createResource(
    () => {
      const x = d();
      return x?.highlight && x.item.paper ? { x } : false;
    },
    ({ x }) => quoteAttribution(x, "attribution"),
  );

  const deps = noteDeps({
    projectId: pid,
    selfTitle: () => d()?.item.title ?? "",
    openNote: (id) => props.onOpenNote(pid(), id),
  });

  // ── Title ─────────────────────────────────────────────────────────────────
  const [title, setTitle] = createSignal("");
  createEffect(
    on(
      () => d()?.item.title,
      (t) => setTitle(t ?? ""),
    ),
  );
  const autosize = () => {
    if (!titleEl) return;
    titleEl.style.height = "auto";
    titleEl.style.height = `${titleEl.scrollHeight}px`;
  };
  createEffect(on(title, () => queueMicrotask(autosize)));
  const commitTitle = () => {
    const t = title().trim();
    if (!d()) return;
    if (!t) {
      setTitle(d()!.item.title);
      return;
    }
    if (t !== d()!.item.title) void props.session.update({ title: t });
  };

  // ── Tool group ────────────────────────────────────────────────────────────
  const togglePin = () => {
    const x = d();
    if (!x) return;
    void props.session.update({ pinned: !x.item.pinned });
    // D2: the filled/outline glyph swaps, then scales 0.85 → 1 once. Only a click does this.
    queueMicrotask(() => {
      const glyph = pinBtn?.querySelector("svg");
      if (!glyph) return;
      setInstant(glyph, { scale: 0.85 });
      move(glyph, { scale: 1 }, "snappy");
    });
  };
  const copyLink = async () => {
    const x = d();
    if (!x) return;
    try {
      await navigator.clipboard.writeText(wikiLink(x.item.title));
      toast.show({
        title: "Link copied",
        meta: `Paste ${wikiLink(x.item.title)} into another note.`,
        tone: "success",
      });
    } catch {
      toast.show({ title: "Couldn't copy the link", tone: "error" });
    }
  };
  const menuItems = (): MenuEntry[] => {
    const x = d();
    if (!x) return [];
    const others = projects.list.filter((p) => p.id !== x.item.project_id && !p.archived);
    return [
      { id: "window", label: "Open in Notes Window" },
      { id: "export", label: "Export as Markdown…" },
      { kind: "separator" },
      { kind: "header", label: "Type" },
      ...KIND_ITEMS.map((k) => ({ id: `kind:${k.kind}`, label: k.label, checked: x.item.kind === k.kind })),
      ...(others.length
        ? ([{ kind: "separator" }, { kind: "header", label: "Move to project" }] as MenuEntry[]).concat(
            others.map((p) => ({ id: `move:${p.id}`, label: p.title })),
          )
        : []),
      { kind: "separator" },
      { id: "delete", label: "Delete Note", tone: "danger" },
    ];
  };
  const onMenu = async (id: string) => {
    const x = d();
    if (!x) return;
    if (id === "window") void openNotesWindow(x.item.project_id, x.item.id);
    else if (id === "export") void exportNote(x);
    else if (id === "delete") {
      await props.session.flush();
      if (await deleteNote(x.item.project_id, x.item.id, x.item.title)) props.onGone(x.item.id);
    } else if (id.startsWith("kind:")) void props.session.update({ kind: id.slice(5) as NoteKind });
    else if (id.startsWith("move:")) {
      const to = id.slice(5);
      await props.session.flush();
      const r = await call(commands.noteMove(x.item.project_id, x.item.id, to));
      if (!r.ok) {
        toast.show({ title: "Couldn't move the note", meta: r.error.message, tone: "error" });
        return;
      }
      const target = projects.list.find((p) => p.id === to);
      toast.show({
        title: `Moved to ${target?.title ?? "the project"}`,
        meta: "Links to the manuscript were removed.",
        tone: "success",
      });
      props.onGone(x.item.id);
    }
  };

  // ── Rendering ─────────────────────────────────────────────────────────────
  const meta = () => {
    const x = d();
    if (!x) return "";
    const parts = [];
    if (props.showProject) parts.push(projectLabel(projectById(x.item.project_id), x.item.project_title));
    if (x.item.pinned) parts.push("Pinned");
    parts.push(editedLabel(x.item.updated, now()));
    return parts.join(" · ");
  };

  return (
    <div class={s.pane}>
      <div class={s.toolbar}>
        <Show when={props.search?.trim()}>
          <div class={s.matchPill} role="group" aria-label={t("research.matchesInThisNote")}>
            <span class={s.matchText}>
              <Show when={matches().length} fallback="No matches">
                <b class={s.matchCurrent}>{current() + 1}</b> {t("research.of")} {matches().length}{" "}
                {matches().length === 1 ? "match" : "matches"}
              </Show>
            </span>
            <button type="button" class={s.matchBtn} aria-label={t("research.previousMatch", { prevEnter: KEY_LABELS.shiftEnter })} onClick={() => go(-1)}>
              <ChevronUpSmall />
            </button>
            <button type="button" class={s.matchBtn} aria-label={t("research.nextMatch", { enter: KEY_LABELS.enter })} onClick={() => go(1)}>
              <ChevronDownSmall />
            </button>
          </div>
        </Show>
        <Show when={d()}>
          <ToolbarGroup
            label={t("research.noteTools")}
            items={[
              {
                id: "pin",
                icon: Pin,
                label: d()!.item.pinned ? "Unpin" : "Pin",
                on: d()!.item.pinned,
                buttonRef: (el) => (pinBtn = el),
                onClick: togglePin,
              },
              {
                id: "link",
                icon: LinkChain,
                label: t("research.copyLink"),
                onClick: () => void copyLink(),
              },
              {
                id: "more",
                icon: MoreDots,
                label: t("research.more2"),
                buttonRef: (el) => (moreBtn = el),
                onClick: () => setMenuOpen((o) => !o),
              },
            ]}
          />
          <MenuPopover
            open={menuOpen()}
            onClose={() => setMenuOpen(false)}
            anchor={() => moreBtn ?? null}
            placement="bottom-end"
            width={220}
            items={menuItems()}
            onSelect={(id) => void onMenu(id)}
            label={t("research.noteActions")}
          />
        </Show>
        <Button
          variant="create"
          label={newNoteLabel()}
          icon={<Create />}
          onClick={() => props.onNew()}
        />
      </div>
      <Show
        when={d()}
        fallback={
          <div class={s.placeholder}>{props.session.loading() ? "" : "Select a note or create one."}</div>
        }
      >
        {(x) => (
          <>
            <div class={s.scroll}>
              <article class={s.column}>
                <div class={s.meta}>{meta()}</div>
                <textarea
                  ref={titleEl}
                  class={s.title}
                  rows={1}
                  value={title()}
                  aria-label={t("research.noteTitle")}
                  spellcheck={false}
                  onInput={(e) => {
                    setTitle(e.currentTarget.value.replace(/\n/g, " "));
                    autosize();
                  }}
                  onBlur={commitTitle}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      commitTitle();
                      view()?.focus();
                    } else if (e.key === "Escape") {
                      setTitle(x().item.title);
                      e.currentTarget.blur();
                    }
                  }}
                />
                <Properties detail={x()} />
                <NoteBody
                  doc={props.session.doc()}
                  projectId={pid}
                  variant="note"
                  class={s.body}
                  attribution={attribution() ?? null}
                  search={props.search}
                  placeholder={t("research.writeCiteWithLinkNotesWith")}
                  onChange={(t) => {
                    setText(t);
                    props.session.edit(t);
                  }}
                  onView={setView}
                  completion={deps.completion}
                  interactions={deps.interactions}
                />
                <Show when={x().item.kind === "paper" && x().item.paper}>
                  {(p) => <PaperHighlights projectId={x().item.project_id} citekey={p().citekey} variant="note" />}
                </Show>
                <div class={s.spacer} />
                <LinkedFrom
                  backlinks={x().backlinks}
                  onNote={(id) => props.onOpenNote(x().item.project_id, id)}
                  projectId={x().item.project_id}
                />
              </article>
            </div>
            <div class={s.barWrap}>
              <FormatBar view={view} saveState={props.session.saveState()} />
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

function Properties(props: { detail: NoteDetail }) {
  const paper = () => props.detail.item.paper;
  const links = () => props.detail.links;
  return (
    <div class={s.props}>
      <Show when={paper()}>
        {(p) => (
          <div class={s.prop}>
            <span class={s.propLabel}>{t("research.source")}</span>
            <div class={s.propValue}>
              <span class={s.source}>
                {p().title} <span class={s.sourceDetail}>· {sourceDetail(p())}</span>
              </span>
              <span class={s.sourceKey}>@{p().citekey}</span>
            </div>
          </div>
        )}
      </Show>
      <Show when={links().length}>
        <div class={cx(s.prop, s.propUsed)}>
          <span class={s.propLabel}>{t("research.usedIn")}</span>
          <div class={s.usedList}>
            <For each={links()}>
              {(u, i) => (
                <Show
                  when={!u.lost}
                  fallback={
                    <span class={s.lost}>
                      {t("research.anchorLost")} {u.label}
                      <button type="button" class={s.relink} onClick={() => void relink(props.detail, i())}>
                        {t("research.relinkToCursor")}
                      </button>
                    </span>
                  }
                >
                  <button
                    type="button"
                    class={s.used}
                    onClick={() =>
                      editorNav.open({ path: u.file, offset: u.offset, flash: true, center: true })
                    }
                  >
                    {usageLabel(u)}
                  </button>
                </Show>
              )}
            </For>
          </div>
        </div>
      </Show>
    </div>
  );
}

async function relink(detail: NoteDetail, index: number) {
  const { citeTarget } = await import("~/features/research");
  const t = await citeTarget(detail.item.project_id);
  if (!t || t.offset === null) {
    toast.show({
      title: "Place the cursor in the manuscript first",
      meta: "The note is linked to the editor's cursor.",
      tone: "info",
    });
    return;
  }
  const r = await call(
    commands.noteRelink(detail.item.project_id, detail.item.id, index, {
      file: t.path,
      offset: t.offset,
      exact: "",
    }),
  );
  if (r.ok) toast.show({ title: `Linked to ${t.label}`, tone: "success" });
  else toast.show({ title: "Couldn't relink the note", meta: r.error.message, tone: "error" });
}

function LinkedFrom(props: { backlinks: Backlink[]; projectId: string; onNote: (id: string) => void }) {
  return (
    <Show when={props.backlinks.length}>
      <footer class={s.linked}>
        <span class={s.linkedLabel}>{t("research.linkedFrom")}</span>
        <For each={props.backlinks}>
          {(b, i) => (
            <>
              <Show when={i() > 0}>
                <span class={s.linkedDot} aria-hidden="true">
                  ·
                </span>
              </Show>
              {b.kind === "note" ? (
                <button type="button" class={s.linkedNote} onClick={() => props.onNote(b.id)}>
                  {b.title}
                </button>
              ) : (
                <button
                  type="button"
                  class={s.linkedFile}
                  onClick={() =>
                    editorNav.open({ path: b.file, offset: b.offset, flash: true, center: true })
                  }
                >
                  {baseName(b.file)}:{b.line}
                </button>
              )}
            </>
          )}
        </For>
      </footer>
    </Show>
  );
}

async function exportNote(x: NoteDetail) {
  let dest: string | null;
  try {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const slug =
      x.item.title
        .replace(/[^\w\s-]/g, "")
        .trim()
        .replace(/\s+/g, "-")
        .toLowerCase() || "note";
    dest = await save({
      title: "Export note",
      defaultPath: `${slug}.md`,
      filters: [{ name: "Markdown", extensions: ["md"] }],
    });
  } catch {
    dest = null;
  }
  if (!dest) return;
  const r = await call(commands.noteExport(x.item.project_id, x.item.id, dest));
  if (r.ok) toast.show({ title: "Note exported", meta: dest, tone: "success" });
  else toast.show({ title: "Couldn't export the note", meta: r.error.message, tone: "error" });
}
