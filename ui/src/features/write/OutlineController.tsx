/**
 * Sidebar OUTLINE for the Manuscript (03A, Issue 2 §2.3). Mirrors `outline_get`
 * (+ `outline://changed`) into `setProjectNav({ outline })` and handles the
 * row interactions the shell forwards: click chapter / section, context menu
 * (Rename, Set target words…, Mark as done, Move up/down, Delete), drag to
 * reorder (1:1, neighbours make room, drop settles with `spring.momentum`).
 */
import { createEffect, createSignal, onCleanup, Show, untrack, type Accessor } from "solid-js";
import { Button } from "~/components/Button";
import { MenuPopover, type MenuEntry } from "~/components/Menu";
import { Sheet } from "~/components/Sheet";
import type { OutlineChapter } from "~/components/SidebarItem";
import { toast } from "~/components/Toast";
import { createVelocityTracker, move, rubberband, setInstant } from "~/design/motion";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type ChapterDto,
  type HeadingDto,
  type OutlineDto,
  type Result,
} from "~/ipc/client";
import { t } from "~/i18n";
import { projectNavHandlers, setProjectNav } from "~/shell/projectNav";
import { peekDoc } from "./docs";
import { level2, toOutlineChapters, toOutlineParts } from "./model";
import { PromptPopover, type PromptSpec } from "./PromptPopover";
import { previewNav, type EditorTarget } from "./seams";
import s from "./OutlineController.module.css";

export type OutlineStore = {
  outline: Accessor<OutlineDto | null>;
  refetch: () => Promise<void>;
  chapterFor: (file: string | null) => ChapterDto | undefined;
  /** Commands return the new outline: apply it without waiting for the event. */
  set: (o: OutlineDto) => void;
};

/** Load + live-update the outline of a project (owner: the Manuscript view). */
export function createOutline(projectId: Accessor<string>): OutlineStore {
  const [outline, setOutline] = createSignal<OutlineDto | null>(null);
  let seq = 0;
  const refetch = async () => {
    const mine = ++seq;
    const r = await call(commands.outlineGet(untrack(projectId)));
    if (mine === seq && r.ok) setOutline(r.data);
  };
  createEffect(() => {
    projectId();
    setOutline(null);
    void refetch();
  });
  if (inTauri) {
    let unlisten: (() => void) | undefined;
    let alive = true;
    void events.outlineChanged
      .listen((e) => {
        if (e.payload.project_id === untrack(projectId)) void refetch();
      })
      .then((u) => (alive ? (unlisten = u) : u()));
    onCleanup(() => {
      alive = false;
      unlisten?.();
    });
  }
  return {
    outline,
    refetch,
    chapterFor: (file) => (file ? outline()?.chapters.find((c) => c.file === file) : undefined),
    set: (o) => setOutline(o),
  };
}

export type OutlineControllerProps = {
  projectId: string;
  store: OutlineStore;
  currentFile: Accessor<string | null>;
  open: (target: EditorTarget) => void;
};

export function OutlineController(props: OutlineControllerProps) {
  const [menu, setMenu] = createSignal<{ chapter: ChapterDto; x: number; y: number } | null>(null);
  const [prompt, setPrompt] = createSignal<PromptSpec | null>(null);
  const [confirmDelete, setConfirmDelete] = createSignal<ChapterDto | null>(null);
  const [deleting, setDeleting] = createSignal(false);

  const dto = () => props.store.outline();
  const byNumber = (ch: OutlineChapter) => dto()?.chapters.find((c) => c.number === ch.number);

  createEffect(() => {
    const o = dto();
    setProjectNav("outline", o ? toOutlineChapters(o, props.currentFile()) : []);
    setProjectNav("partsBefore", o ? toOutlineParts(o.parts_before, props.currentFile()) : []);
    setProjectNav("partsAfter", o ? toOutlineParts(o.parts_after, props.currentFile()) : []);
  });
  onCleanup(() => {
    setProjectNav("outline", []);
    setProjectNav("partsBefore", []);
    setProjectNav("partsAfter", []);
  });

  const apply = async (p: ReturnType<typeof commands.outlineGet>, title: string) => {
    const r: Result<OutlineDto> = await call(p);
    if (r.ok) props.store.set(r.data);
    else fail(title, r.error);
  };
  const fail = (title: string, e: AppError) => toast.show({ title, meta: e.message, tone: "error" });

  // ── Clicks ──────────────────────────────────────────────────────────────
  /** Move the preview to the page of the heading `find` picks (the engine has the last build's pages). */
  const revealHeadingPage = (find: (headings: HeadingDto[]) => HeadingDto | undefined) => {
    void call(commands.engineDocumentInfo(props.projectId)).then((r) => {
      if (!r.ok) return;
      const h = find(r.data.headings);
      if (h) previewNav.revealPage(h.page);
    });
  };
  projectNavHandlers.onChapter = (ch) => {
    const c = byNumber(ch);
    if (!c) return;
    props.open({ path: c.file, offset: 0 });
    // The chapter's own heading is the document's top level (`\chapter`, or `\section` in an article).
    // The engine reports the top heading as level 1 even in article classes; accept both.
    const level = untrack(dto)?.top_level ?? 1;
    const top = (h: HeadingDto) => h.level === 1 || h.level === level;
    revealHeadingPage(
      (headings) =>
        headings.find((h) => h.path === c.file && top(h)) ??
        headings.find((h) => top(h) && h.text.trim() === c.title.trim()),
    );
  };
  projectNavHandlers.onSection = (ch, i) => {
    const c = byNumber(ch);
    const sec = c && level2(c)[i];
    if (!c || !sec) return;
    props.open({ path: c.file, offset: sec.offset, center: true, flash: true });
    revealHeadingPage(
      (headings) =>
        headings.find((h) => h.path === c.file && h.offset === sec.offset) ??
        headings.find((h) => h.level >= 2 && h.text.trim() === sec.title.trim()),
    );
  };
  // Document parts: open the part's file (or the clicked language's file), at its offset in a shared file.
  projectNavHandlers.onPart = (part, fileIndex) => {
    const o = untrack(dto);
    const p = o && [...o.parts_before, ...o.parts_after].find((x) => x.key === part.key);
    const file = p?.files[fileIndex ?? 0];
    if (!file) return;
    props.open(
      file.offset != null
        ? { path: file.path, offset: file.offset, center: true, flash: true }
        : { path: file.path, offset: 0 },
    );
  };
  projectNavHandlers.onChapterMenu = (ch, e) => {
    const c = byNumber(ch);
    if (c) setMenu({ chapter: c, x: e.clientX, y: e.clientY });
  };
  projectNavHandlers.onChapterPointerDown = (ch, e, row) => startDrag(ch, e, row);
  onCleanup(() => {
    projectNavHandlers.onChapter = undefined;
    projectNavHandlers.onSection = undefined;
    projectNavHandlers.onPart = undefined;
    projectNavHandlers.onChapterMenu = undefined;
    projectNavHandlers.onChapterPointerDown = undefined;
  });

  // ── Context menu ────────────────────────────────────────────────────────
  const menuItems = (): MenuEntry[] => {
    const m = menu();
    if (!m) return [];
    const n = dto()?.chapters.length ?? 0;
    return [
      { id: "rename", label: t("write.outline.renameChapter") },
      { id: "target", label: t("write.outline.target") },
      { id: "done", label: m.chapter.done ? t("write.outline.markNotDone") : t("write.outline.markDone") },
      { kind: "separator" },
      { id: "up", label: t("write.outline.moveUp"), disabled: m.chapter.number <= 1 },
      { id: "down", label: t("write.outline.moveDown"), disabled: m.chapter.number >= n },
      { kind: "separator" },
      { id: "delete", label: t("write.outline.deleteChapter"), tone: "danger" },
    ];
  };
  const onMenu = (id: string) => {
    const m = menu();
    if (!m) return;
    const c = m.chapter;
    const anchor = { x: m.x, y: m.y, width: 0, height: 0 };
    const pid = props.projectId;
    switch (id) {
      case "rename":
        setPrompt({
          title: t("write.outline.renameTitle"),
          initial: c.title,
          confirm: t("write.outline.rename"),
          anchor,
          hint: t("write.outline.renameHint"),
          submit: async (title) => {
            if (!title) return t("write.outline.enterTitle");
            // The rename saves the Rust buffer: send the editor's last keystrokes first.
            await peekDoc(pid, c.file)?.save();
            const r = await call(commands.outlineRenameChapter(pid, c.file, title));
            if (!r.ok) return r.error.message;
            props.store.set(r.data);
            return null;
          },
        });
        break;
      case "target":
        setPrompt({
          title: t("write.outline.targetTitle"),
          initial: c.target_words ? String(c.target_words) : "",
          placeholder: t("write.outline.targetPlaceholder"),
          confirm: t("write.outline.targetSet"),
          anchor,
          submit: async (v) => {
            const n = v ? Number(v.replace(/[,.\s]/g, "")) : null;
            if (n !== null && (!Number.isInteger(n) || n <= 0)) return t("write.outline.enterNumber");
            const r = await call(commands.outlineSetTarget(pid, c.file, n));
            if (!r.ok) return r.error.message;
            props.store.set(r.data);
            return null;
          },
        });
        break;
      case "done":
        void apply(commands.outlineSetDone(pid, c.file, !c.done), t("write.outline.failedUpdate"));
        break;
      case "up":
        void apply(commands.outlineMove(pid, c.file, c.number - 2), t("write.outline.failedMove"));
        break;
      case "down":
        void apply(commands.outlineMove(pid, c.file, c.number), t("write.outline.failedMove"));
        break;
      case "delete":
        setConfirmDelete(c);
        break;
    }
  };

  const doDelete = async () => {
    const c = confirmDelete();
    if (!c) return;
    setDeleting(true);
    // The Trash gets the latest text: flush the open editor buffer first.
    await peekDoc(props.projectId, c.file)?.save();
    const r = await call(commands.outlineDeleteChapter(props.projectId, c.file));
    setDeleting(false);
    if (!r.ok) return fail(t("write.outline.failedDelete"), r.error);
    props.store.set(r.data);
    setConfirmDelete(null);
  };

  // ── Drag to reorder ─────────────────────────────────────────────────────
  function startDrag(ch: OutlineChapter, e: PointerEvent, row: HTMLElement) {
    if (e.button !== 0) return;
    const c = byNumber(ch);
    const list = row.parentElement;
    if (!c || !list) return;
    const startY = e.clientY;
    const pointerId = e.pointerId;
    let started = false;
    const vel = createVelocityTracker();
    const rows = () => [...list.querySelectorAll<HTMLElement>("[data-outline-row]")];
    // Each chapter moves with its expanded sections block (current chapter).
    const groupOf = (r: HTMLElement) => {
      const n = r.dataset.outlineRow!;
      const sec = list.querySelector<HTMLElement>(`[data-outline-sections="${n}"]`);
      return sec ? [r, sec] : [r];
    };
    let groups: { n: number; els: HTMLElement[]; top: number; height: number }[] = [];
    let me: (typeof groups)[number] | undefined;
    let target = c.number - 1;
    const shifts = new Map<number, number>();

    const begin = () => {
      started = true;
      groups = rows().map((r) => {
        const els = groupOf(r);
        for (const el of els) setInstant(el, { y: 0 });
        const top = els[0]!.getBoundingClientRect().top;
        const bottom = els[els.length - 1]!.getBoundingClientRect().bottom;
        return { n: Number(r.dataset.outlineRow), els, top, height: bottom - top };
      });
      me = groups.find((g) => g.n === c.number);
      row.setPointerCapture(pointerId);
      for (const el of me?.els ?? []) el.classList.add(s.dragging!);
    };
    const onMove = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      const dy = ev.clientY - startY;
      if (!started) {
        if (Math.abs(dy) < 4) return;
        begin();
      }
      if (!me) return;
      vel.push(ev.clientY);
      const first = groups[0]!;
      const last = groups[groups.length - 1]!;
      const min = first.top - me.top;
      const max = last.top + last.height - (me.top + me.height);
      let y = dy;
      if (y < min) y = min + rubberband(y - min, 200);
      if (y > max) y = max + rubberband(y - max, 200);
      for (const el of me.els) setInstant(el, { y });
      const center = me.top + me.height / 2 + y;
      const others = groups.filter((g) => g !== me);
      let t = 0;
      while (t < others.length && center > others[t]!.top + others[t]!.height / 2) t++;
      if (t === target) return;
      target = t;
      const myIndex = groups.indexOf(me);
      others.forEach((g, i) => {
        const orig = groups.indexOf(g);
        const shift = orig > myIndex && i < t ? -me!.height : orig < myIndex && i >= t ? me!.height : 0;
        if ((shifts.get(g.n) ?? 0) !== shift) {
          shifts.set(g.n, shift);
          for (const el of g.els) move(el, { y: shift }, "default");
        }
      });
    };
    const onUp = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      row.removeEventListener("pointermove", onMove);
      row.removeEventListener("pointerup", onUp);
      row.removeEventListener("pointercancel", onUp);
      if (!started || !me) return;
      // Swallow the click that follows a drag.
      row.addEventListener("click", (ce) => ce.stopPropagation(), { capture: true, once: true });
      for (const el of me.els) el.classList.remove(s.dragging!);
      const velocity = vel.velocity();
      const dragged = me;
      const before = new Map(groups.map((g) => [g.n, g.els[0]!.getBoundingClientRect().top]));
      const settle = () => {
        // FLIP every row from where it is on screen into its new slot.
        for (const g of groups) {
          for (const el of g.els) setInstant(el, { y: 0 });
        }
        for (const r of rows()) {
          const els = groupOf(r);
          // Rows are re-numbered after the move: match them by their text.
          const title = r.textContent;
          const prev = groups.find((g) => g.els[0]!.textContent === title);
          const from = prev ? before.get(prev.n) : undefined;
          if (from === undefined) continue;
          const delta = from - els[0]!.getBoundingClientRect().top;
          for (const el of els) {
            setInstant(el, { y: delta });
            if (prev === dragged) move(el, { y: 0 }, "momentum", velocity);
            else if (delta) move(el, { y: 0 }, "default");
          }
        }
      };
      const to = target;
      if (to === dragged.n - 1) {
        for (const el of dragged.els) move(el, { y: 0 }, "momentum", velocity);
        for (const g of groups) if (g !== dragged) for (const el of g.els) move(el, { y: 0 }, "default");
        return;
      }
      // Optimistic: reorder locally, then persist.
      const o = dto();
      if (o) {
        const chapters = [...o.chapters];
        const [moved] = chapters.splice(dragged.n - 1, 1);
        chapters.splice(to, 0, moved!);
        props.store.set({ ...o, chapters: chapters.map((x, i) => ({ ...x, number: i + 1 })) });
        queueMicrotask(settle);
      }
      void call(commands.outlineMove(props.projectId, c.file, to)).then((r) => {
        if (r.ok) props.store.set(r.data);
        else {
          if (o) props.store.set(o);
          fail(t("write.outline.failedMove"), r.error);
        }
      });
    };
    row.addEventListener("pointermove", onMove);
    row.addEventListener("pointerup", onUp);
    row.addEventListener("pointercancel", onUp);
  }

  return (
    <>
      <MenuPopover
        open={!!menu()}
        onClose={() => setMenu(null)}
        anchor={() => {
          const m = menu();
          return m ? { x: m.x, y: m.y, width: 0, height: 0 } : null;
        }}
        placement="bottom-start"
        width={210}
        label={t("write.outline.menuLabel")}
        items={menuItems()}
        onSelect={onMenu}
      />
      <PromptPopover spec={prompt()} onClose={() => setPrompt(null)} />
      <Sheet open={!!confirmDelete()} onClose={() => setConfirmDelete(null)} onConfirm={() => void doDelete()} width={460} label={t("write.outline.deleteTitle")}>
        <div class={s.confirm}>
          <h2 class={s.confirmTitle}>{t("write.outline.deleteQuestion", { title: confirmDelete()?.title ?? "" })}</h2>
          <p class={s.confirmBody}>{t("write.outline.deleteBody", { file: confirmDelete()?.file ?? "" })}</p>
          <div class={s.confirmActions}>
            <Button variant="secondary" size={30} onClick={() => setConfirmDelete(null)}>
              {t("write.prompt.cancel")}
            </Button>
            <Show when={confirmDelete()}>
              <Button variant="primary" size={30} tone="danger" loading={deleting()} onClick={() => void doDelete()}>
                {t("write.outline.deleteConfirm")}
              </Button>
            </Show>
          </div>
        </div>
      </Sheet>
    </>
  );
}
