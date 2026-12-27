/**
 * The one "+" menu of the document bar (19A; Issue 12 §1 Insert and Manage):
 * New Chapter / Add Figure…, then Blocks: search, rows (name, first line,
 * language), damaged and newer files, "Save Selection as Block…" and "Import…".
 *
 * `+` opens it with focus on the first action; "Insert Block…" (Edit menu, ⌘K)
 * opens the same menu with the cursor in the search field. Only the block list
 * scrolls after about six rows.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { MenuPopover, type MenuEntry } from "~/components/Menu";
import { Popover } from "~/components/Popover";
import { toast } from "~/components/Toast";
import { t, tn } from "~/i18n";
import { events, type Block } from "~/ipc/client";
import {
  badFileTitle,
  blockEntries,
  classifyBlocks,
  deleteBlock,
  documentLanguage,
  duplicateBlock,
  filterBlocks,
  hiddenEngineLabel,
  importBlockFiles,
  lineSegments,
  refreshBlocks,
  revealBlock,
  summarizeImport,
  syntaxLabel,
  undoDeleteBlock,
  type Engine,
  type VisibleBlock,
} from "./store";
import s from "./BlockMenu.module.css";

export type BlockMenuProps = {
  open: boolean;
  /** True when opened by "Insert Block…" (⌘K / Edit menu): focus the search field. */
  focusSearch: boolean;
  anchor: HTMLElement | null;
  onClose: () => void;
  projectId: string;
  /** The project's writing language (`en`, `de`, `en+de`). */
  language: string;
  engine: Engine | null;
  /** A Typst/LaTeX text file is open in the editor: blocks and Add Figure work. */
  canTarget: boolean;
  hasSelection: boolean;
  /** "New Chapter" / "New Section" from the outline. */
  newChapterLabel: string;
  /** Add Figure needs a Typst/LaTeX file in the editor. */
  figureEnabled: boolean;
  onNewChapter: (anchor: HTMLElement) => void;
  onAddFigure: () => void;
  onSaveSelection: () => void;
  onEditBlock: (file: string, block: Block) => void;
  onInsertBlock: (file: string, block: Block) => Promise<{ ok: boolean; message?: string }>;
};

function ChapterIcon() {
  return (
    <svg class={s.rowIcon} width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <rect x="2.5" y="1.5" width="9" height="11" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.1" />
      <path d="M4.5 4.5h5M4.5 7h5M4.5 9.5h3" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" />
    </svg>
  );
}

function FigureIcon() {
  return (
    <svg class={s.rowIcon} width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <rect x="1.75" y="2.5" width="10.5" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.1" />
      <path
        d="M2.5 10.5l3-3 2.25 2.25L9.25 8.25l2.25 2.25"
        fill="none"
        stroke="currentColor"
        stroke-width="1.1"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
      <circle cx="9.25" cy="5.25" r="0.9" fill="currentColor" />
    </svg>
  );
}

function SearchIcon() {
  return (
    <svg class={s.searchIcon} width="12" height="12" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4" />
      <path d="M10.5 10.5L14 14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
    </svg>
  );
}

function MoreIcon() {
  return (
    <svg width="14" height="4" viewBox="0 0 14 4" aria-hidden="true">
      <circle cx="2" cy="2" r="1.4" fill="currentColor" />
      <circle cx="7" cy="2" r="1.4" fill="currentColor" />
      <circle cx="12" cy="2" r="1.4" fill="currentColor" />
    </svg>
  );
}

type RowMenuState = { file: string; block: Block; rect: DOMRect };

/** Fixed geometry of the virtual block list (CSS `.row` is 49 high, `.list` 294). */
const ROW_H = 49;
const VIEW_H = 294;
const OVERSCAN = 4;

export function BlockMenu(props: BlockMenuProps) {
  const [query, setQuery] = createSignal("");
  const [active, setActive] = createSignal(-1);
  const [scrollTop, setScrollTop] = createSignal(0);
  const [rowMenu, setRowMenu] = createSignal<RowMenuState | null>(null);
  const [importing, setImporting] = createSignal(false);
  let listEl: HTMLDivElement | undefined;
  let inserting = false;

  const lang = () => documentLanguage(props.language);
  const list = createMemo(() => classifyBlocks(blockEntries(), props.engine, lang()));
  const visible = createMemo(() => filterBlocks(list().visible, query()));
  const trimmed = () => query().trim();
  // Only the visible slice of rows is in the DOM: 200 blocks open instantly.
  const startIdx = () => Math.max(0, Math.floor(scrollTop() / ROW_H) - OVERSCAN);
  const endIdx = () => Math.min(visible().length, Math.ceil((scrollTop() + VIEW_H) / ROW_H) + OVERSCAN);
  const windowItems = createMemo(() => {
    const rows = visible();
    const out: { item: VisibleBlock; index: number }[] = [];
    for (let i = startIdx(); i < endIdx(); i++) out.push({ item: rows[i]!, index: i });
    return out;
  });
  const isEmptyLibrary = () =>
    list().visible.length === 0 && list().damaged.length === 0 && list().newer.length === 0 && list().hidden === 0;

  // Opening re-reads the folder (copied-in files appear) and resets the search.
  createEffect(
    on(
      () => props.open,
      (open) => {
        if (!open) return;
        setQuery("");
        setActive(-1);
        setScrollTop(0);
        if (listEl) listEl.scrollTop = 0;
        setRowMenu(null);
        void refreshBlocks();
      },
    ),
  );

  // Search changes highlight the first match so typing + Enter inserts it
  // (also when the list arrives after the query was typed).
  createEffect(
    on(
      [trimmed, () => visible().length],
      ([q, count], prev) => {
        if (prev && prev[0] === q) {
          if (q && active() < 0 && count > 0) setActive(0);
          return;
        }
        if (listEl) listEl.scrollTop = 0;
        setScrollTop(0);
        if (!q) setActive(-1);
        else setActive(count > 0 ? 0 : -1);
      },
      { defer: true },
    ),
  );

  // Keyboard movement keeps the active row inside the 294 px scroll window.
  createEffect(
    on(active, (i) => {
      if (i < 0 || !listEl) return;
      const top = i * ROW_H;
      const cur = listEl.scrollTop;
      if (top < cur) listEl.scrollTop = top;
      else if (top + ROW_H > cur + VIEW_H) listEl.scrollTop = top + ROW_H - VIEW_H;
      setScrollTop(listEl.scrollTop);
    }),
  );

  onMount(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    events.blocksChanged
      .listen(() => {
        if (alive) void refreshBlocks();
      })
      .then((u) => {
        if (alive) unlisten = u;
        else return u?.();
      })
      .catch(() => {
        // Plain browser (no Tauri): no block events.
      });
    onCleanup(() => {
      alive = false;
      const u = unlisten;
      unlisten = undefined;
      if (u) void Promise.resolve().then(() => u()).catch(() => {});
    });
  });

  const insert = async (item: VisibleBlock) => {
    if (!props.canTarget || inserting) return;
    inserting = true;
    props.onClose();
    const result = await props.onInsertBlock(item.file, item.block);
    inserting = false;
    if (!result.ok) {
      toast.show({ title: t("blocks.action.insertFailed"), meta: result.message, tone: "error" });
    }
  };

  const saveSelection = () => {
    if (!props.canTarget || !props.hasSelection) return;
    props.onClose();
    props.onSaveSelection();
  };

  const newChapter = () => {
    const anchor = props.anchor;
    props.onClose();
    if (anchor) props.onNewChapter(anchor);
  };

  const addFigure = () => {
    if (!props.figureEnabled) return;
    props.onClose();
    props.onAddFigure();
  };

  const openRowMenu = (e: MouseEvent, item: VisibleBlock) => {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setRowMenu({ file: item.file, block: item.block, rect });
    props.onClose();
  };

  const rowMenuEntries = (): MenuEntry[] => [
    { id: "edit", label: t("blocks.menu.edit") },
    { id: "duplicate", label: t("blocks.menu.duplicate") },
    { id: "reveal", label: t("blocks.menu.showInFinder") },
    { kind: "separator" },
    { id: "delete", label: t("blocks.menu.delete"), tone: "danger" },
  ];

  const onRowMenu = async (id: string) => {
    const menu = rowMenu();
    setRowMenu(null);
    if (!menu) return;
    if (id === "edit") {
      props.onEditBlock(menu.file, menu.block);
    } else if (id === "duplicate") {
      const copy = await duplicateBlock(menu.block);
      if (!copy) toast.show({ title: t("blocks.menu.duplicateFailed"), tone: "error" });
    } else if (id === "reveal") {
      const ok = await revealBlock(menu.file);
      if (!ok) toast.show({ title: t("blocks.menu.revealFailed"), tone: "error" });
    } else if (id === "delete") {
      const deleted = await deleteBlock(menu.block);
      if (!deleted) {
        toast.show({ title: t("blocks.menu.deleteFailed"), tone: "error" });
        return;
      }
      const toastId = toast.show({
        title: t("blocks.menu.deleted"),
        icon: <span aria-hidden="true" />,
        duration: 7000,
        actions: [
          {
            label: t("blocks.menu.undo"),
            onClick: () => {
              toast.dismiss(toastId);
              void undoDeleteBlock(deleted.token).then((restored) => {
                if (restored) toast.show({ title: t("blocks.menu.undoDeleted"), icon: <span aria-hidden="true" />, duration: 3000 });
                else toast.show({ title: t("blocks.menu.undoFailed"), tone: "error" });
              });
            },
          },
        ],
      });
    }
  };

  const runImport = async () => {
    if (importing()) return;
    setImporting(true);
    let paths: string[];
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        multiple: true,
        directory: false,
        title: t("blocks.menu.import"),
        filters: [{ name: "Block files", extensions: ["toml"] }],
      });
      paths = Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
    } catch {
      paths = [];
    }
    if (!paths.length) {
      setImporting(false);
      return;
    }
    props.onClose();
    const items = await importBlockFiles(paths);
    setImporting(false);
    if (!items) {
      toast.show({ title: t("blocks.import.failed"), tone: "error" });
      return;
    }
    const sum = summarizeImport(items);
    if (sum.failed) toast.show({ title: t("blocks.import.failed"), tone: "error" });
    if (sum.imported) toast.show({ title: tn("blocks.import.done", sum.imported), icon: <span aria-hidden="true" />, duration: 3500 });
    else if (sum.newer) toast.show({ title: t("blocks.import.newer"), icon: <span aria-hidden="true" />, duration: 3500 });
    else if (sum.duplicate) toast.show({ title: t("blocks.import.duplicate"), icon: <span aria-hidden="true" />, duration: 3500 });
  };

  const saveHint = () =>
    props.canTarget && !props.hasSelection ? t("blocks.menu.selectFirst") : null;
  const figureHint = () => (!props.canTarget ? t("blocks.menu.openFileFirst") : null);

  const onSearchKeyDown = (e: KeyboardEvent) => {
    const rows = visible();
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (!rows.length) return;
      setActive((i) => (i < 0 ? 0 : Math.min(rows.length - 1, i + 1)));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (!rows.length) return;
      setActive((i) => (i < 0 ? rows.length - 1 : Math.max(0, i - 1)));
    } else if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      const i = active();
      if (i >= 0 && rows[i]) void insert(rows[i]!);
    } else if (e.key === "Escape" && trimmed()) {
      e.preventDefault();
      e.stopPropagation();
      setQuery("");
      setActive(-1);
    }
  };

  const rowDomId = (i: number) => `block-menu-row-${i}`;
  const textFile = () => props.canTarget;

  return (
    <>
      <Popover
        open={props.open}
        onClose={props.onClose}
        anchor={() => props.anchor}
        placement="bottom-end"
        offset={6}
        width={360}
        material="glass"
        role="dialog"
        label={t("blocks.menu.add")}
        class={s.popover}
      >
        <div
          class={s.menu}
          data-block-menu
          tabIndex={-1}
          data-autofocus={props.focusSearch ? undefined : ""}
        >
          <button type="button" class={s.menuRow} onClick={newChapter}>
            <ChapterIcon />
            <span class={s.rowLabel}>{props.newChapterLabel}</span>
          </button>
          <div class={s.rowWrap}>
            <button
              type="button"
              class={s.menuRow}
              aria-disabled={!props.figureEnabled || undefined}
              aria-describedby={figureHint() ? "block-menu-figure-hint" : undefined}
              onClick={addFigure}
            >
              <FigureIcon />
              <span class={s.rowLabel}>{t("blocks.menu.addFigure")}</span>
            </button>
            <Show when={figureHint()}>
              <span id="block-menu-figure-hint" class={`${s.hint} ${s.hintOverlay}`}>
                {figureHint()}
              </span>
            </Show>
          </div>

          <div class={s.heading}>
            <span>{t("blocks.menu.heading")}</span>
          </div>

          <Show when={textFile()}>
            <div class={s.search}>
              <SearchIcon />
              <input
                class={s.searchInput}
                type="text"
                value={query()}
                placeholder={t("blocks.menu.searchPlaceholder")}
                aria-label={t("blocks.menu.searchLabel")}
                role="combobox"
                aria-expanded="true"
                aria-controls="block-menu-list"
                aria-activedescendant={active() >= 0 ? rowDomId(active()) : undefined}
                autocomplete="off"
                spellcheck={false}
                data-autofocus={props.focusSearch ? "" : undefined}
                onInput={(e) => setQuery(e.currentTarget.value)}
                onKeyDown={onSearchKeyDown}
              />
            </div>
          </Show>

          <div
            ref={listEl}
            id="block-menu-list"
            class={s.list}
            classList={{ [s.listGrey!]: !textFile() }}
            role="listbox"
            aria-label={t("blocks.menu.resultsLabel")}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
          >
            <Show when={isEmptyLibrary()}>
              <div class={s.empty}>
                <div class={s.emptyTitle}>{t("blocks.menu.emptyTitle")}</div>
                <div class={s.emptyBody}>{t("blocks.menu.emptyBody")}</div>
                <div class={s.example}>
                  <div class={s.exampleLabel}>{t("blocks.menu.emptyExampleLabel")}</div>
                  <div class={s.exampleText}>{t("blocks.menu.emptyExampleText")}</div>
                </div>
              </div>
            </Show>

            <Show when={!isEmptyLibrary() && visible().length === 0 && trimmed() !== ""}>
              <div class={s.noResult}>{t("blocks.menu.noResult", { query: trimmed() })}</div>
            </Show>

            <Show when={startIdx() > 0}>
              <div style={{ height: `${startIdx() * ROW_H}px` }} aria-hidden="true" />
            </Show>
            <For each={windowItems()}>
              {(w) => (
                <div
                  class={s.row}
                  classList={{ [s.rowActive!]: active() === w.index, [s.rowDisabled!]: !textFile() }}
                  data-block-row={w.item.file}
                >
                  <button
                    type="button"
                    id={rowDomId(w.index)}
                    data-block-index={w.index}
                    role="option"
                    aria-selected={active() === w.index}
                    aria-posinset={w.index + 1}
                    aria-setsize={visible().length}
                    aria-label={`${w.item.block.name}, ${syntaxLabel(w.item.block.syntax)}`}
                    class={s.rowMain}
                    disabled={!textFile()}
                    onPointerEnter={() => textFile() && setActive(w.index)}
                    onPointerLeave={() => setActive((cur) => (cur === w.index ? -1 : cur))}
                    onClick={() => void insert(w.item)}
                  >
                    <span class={s.rowTop}>
                      <span class={s.rowName}>{w.item.block.name}</span>
                      <Show when={textFile()}>
                        <span class={s.lang}>{syntaxLabel(w.item.block.syntax)}</span>
                      </Show>
                    </span>
                    <span class={s.firstLine}>
                      <For each={lineSegments(w.item.block)}>
                        {(seg) =>
                          seg.kind === "field" ? <span class={s.fieldChip}>{seg.name}</span> : <span>{seg.text}</span>
                        }
                      </For>
                    </span>
                  </button>
                  <Show when={textFile()}>
                    <button
                      type="button"
                      class={s.more}
                      aria-label={t("blocks.menu.more", { name: w.item.block.name })}
                      onClick={(e) => openRowMenu(e, w.item)}
                    >
                      <MoreIcon />
                    </button>
                  </Show>
                </div>
              )}
            </For>
            <Show when={endIdx() < visible().length}>
              <div style={{ height: `${(visible().length - endIdx()) * ROW_H}px` }} aria-hidden="true" />
            </Show>

            <For each={list().newer}>
              {(entry) => (
                <div class={s.badRow}>
                  <div class={s.badText}>
                    <div class={s.badName}>{badFileTitle(entry)}</div>
                    <div class={s.badLine}>
                      <span class={s.warnDot} aria-hidden="true" />
                      <span>{t("blocks.menu.newer")}</span>
                    </div>
                  </div>
                  <button type="button" class={s.reveal} onClick={() => void revealBlock(entry.file)}>
                    {t("blocks.menu.showInFinder")}
                  </button>
                </div>
              )}
            </For>

            <For each={list().damaged}>
              {(entry) => (
                <div class={s.badRow}>
                  <div class={s.badText}>
                    <div class={s.badName}>{badFileTitle(entry)}</div>
                    <div class={s.badLine}>
                      <span class={s.warnDot} aria-hidden="true" />
                      <span>{t("blocks.menu.damaged")}</span>
                    </div>
                  </div>
                  <button type="button" class={s.reveal} onClick={() => void revealBlock(entry.file)}>
                    {t("blocks.menu.showInFinder")}
                  </button>
                </div>
              )}
            </For>

            <Show when={list().hidden > 0 && list().hiddenEngine && trimmed() === "" && !isEmptyLibrary()}>
              <div class={s.notShown}>
                {tn("blocks.menu.notShown", list().hidden, { engine: hiddenEngineLabel(list().hiddenEngine!) })}
              </div>
            </Show>
          </div>

          <div class={s.actions}>
            <div class={s.rowWrap}>
              <button
                type="button"
                class={s.menuRow}
                disabled={!props.canTarget || !props.hasSelection}
                aria-describedby={saveHint() ? "block-menu-save-hint" : undefined}
                onClick={saveSelection}
              >
                <span class={s.rowLabel}>{t("blocks.menu.saveSelection")}</span>
              </button>
              <Show when={saveHint()}>
                <span id="block-menu-save-hint" class={`${s.hint} ${s.hintOverlay}`}>
                  {saveHint()}
                </span>
              </Show>
            </div>
            <button type="button" class={s.menuRow} disabled={importing()} onClick={() => void runImport()}>
              <span class={s.rowLabel}>{t("blocks.menu.import")}</span>
            </button>
          </div>
        </div>
      </Popover>

      <MenuPopover
        open={!!rowMenu()}
        onClose={() => {
          setRowMenu(null);
          props.anchor?.focus({ preventScroll: true });
        }}
        anchor={rowMenu()?.rect}
        placement="bottom-start"
        offset={4}
        width={176}
        label={t("blocks.menu.rowMenu", { name: rowMenu()?.block.name ?? "" })}
        items={rowMenuEntries()}
        onSelect={(id) => void onRowMenu(id)}
      />
    </>
  );
}
