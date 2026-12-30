/**
 * ⌘K palette content (00F shell). The glass sheet, scrim, Esc and focus trap
 * are the shell's `PaletteHost`; this renders the query row, grouped results
 * and footer hints. Issue 1: Actions + Projects. Sections come from the
 * registry in `./sections` (Issue 3 adds Papers / Highlights / Notes / Manuscript).
 */
import { createEffect, createMemo, createSignal, For, on, onMount, Show, untrack } from "solid-js";
import { Dynamic } from "solid-js/web";
import { Kbd } from "~/components";
import { Search } from "~/design/icons";
import { move, setInstant, Swap } from "~/design/motion";
import type { PaletteItem, PaletteSection } from "~/ipc/client";
import type { SlotContentProps } from "~/shell/slots";
import { t, tn } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { KEY_LABELS, SHORTCUTS } from "~/shell/shortcuts";
import { Matched, paletteIcon } from "./Highlight";
import { createPaletteSearch, currentProjectId, defaultSearch, type SearchFn } from "./search";
import {
  groupItems,
  paletteHasOpenProject,
  paletteItemVisible,
  paletteSection,
  runPaletteItem,
  type PaletteRowProps,
} from "./sections";
import s from "./CommandPalette.module.css";

const [initialQuery, setInitialQuery] = createSignal("");
/** Prefill the next palette open (deep links, "Search all projects" field). */
export { setInitialQuery as setInitialPaletteQuery };

let searchFn: SearchFn = defaultSearch;
/** Test hook: replace the backend search. */
export function setPaletteSearchForTests(fn: SearchFn | null) {
  searchFn = fn ?? defaultSearch;
}

/** Default row: icon + title (+ subtitle) + trailing shortcut / "Open ↩". */
export function DefaultRow(props: PaletteRowProps) {
  const twoLine = () => !!props.item.subtitle;
  const Icon = () => paletteIcon(props.item.icon);
  const enter = () => paletteSection(props.item.section)?.enterLabel ?? "Open";
  const shortcut = () =>
    props.item.id.startsWith("action:")
      ? SHORTCUTS[props.item.id.slice("action:".length) as keyof typeof SHORTCUTS]
      : props.item.shortcut;
  return (
    <>
      <span class={s.icon}>
        <Dynamic component={Icon()} size={twoLine() ? 18 : 16} />
      </span>
      <span class={s.text}>
        <span class={twoLine() ? s.titleStrong : s.title}>
          <Matched text={props.item.title} matches={props.item.matches} class={s.hit} />
        </span>
        <Show when={props.item.subtitle}>
          <span class={s.subtitle}>{props.item.subtitle}</span>
        </Show>
      </span>
      <span class={s.trailing}>
        <Show
          when={props.selected}
          fallback={<Show when={shortcut()}>{(k) => <span class={s.shortcut}>{k()}</span>}</Show>}
        >
          <span class={s.enter}>{enter()} {KEY_LABELS.enter}</span>
        </Show>
      </span>
    </>
  );
}

export function CommandPalette(props: SlotContentProps<undefined>) {
  const search = createPaletteSearch((q, scope) => searchFn(q, scope));
  const [query, setQuery] = createSignal(untrack(initialQuery));
  const [filter, setFilterSignal] = createSignal<PaletteSection | null>(null);
  const [selected, setSelected] = createSignal(0);
  let input!: HTMLInputElement;
  let list!: HTMLDivElement;

  useScreenReady(search.loaded);
  onMount(() => {
    setInitialQuery("");
    void search.run(query());
    input.focus({ preventScroll: true });
    input.setSelectionRange(input.value.length, input.value.length);
  });

  const groups = createMemo(() => {
    const open = paletteHasOpenProject();
    const all = groupItems(search.results()?.items ?? []).map((g) => ({
      ...g,
      items: g.items.filter((item) => paletteItemVisible(item.id, open)),
    }));
    const f = filter();
    return (f ? all.filter((g) => g.section === f) : all).filter((g) => g.items.length > 0);
  });
  /** The Tab scope also scopes the backend query (up to 50 rows of one section). */
  const setFilter = (f: PaletteSection | null) => {
    setFilterSignal(f);
    void search.run(query(), f);
  };
  const flat = createMemo(() => groups().flatMap((g) => g.items));
  const indexOf = (item: PaletteItem) => flat().indexOf(item);

  // New results: select the best match again.
  createEffect(on(flat, () => setSelected(0), { defer: true }));
  createEffect(
    on(selected, (i) => {
      list?.querySelector<HTMLElement>(`[data-index="${i}"]`)?.scrollIntoView?.({ block: "nearest" });
    }),
  );

  // A11: result list height follows the count with `snappy` (allowed layout
  // animation #1). Rows cross-fade through one keyed Swap, so a keystroke never
  // flickers the whole list.
  const resultKey = () => flat().map((item) => item.id).join("|");
  const contentHeight = () => {
    const swap = list?.firstElementChild as HTMLElement | null;
    return Math.min(544, (swap?.offsetHeight ?? 0) + 14);
  };
  const settleHeight = (animated: boolean) => {
    const target = contentHeight();
    if (!list || target <= 0) return;
    if (animated) {
      const current = list.getBoundingClientRect().height || target;
      setInstant(list, { height: `${current}px` });
      move(list, { height: `${target}px` }, "snappy");
    } else {
      setInstant(list, { height: `${target}px` });
    }
  };
  onMount(() => queueMicrotask(() => settleHeight(false)));
  createEffect(on(resultKey, () => queueMicrotask(() => settleHeight(true)), { defer: true }));

  const onInput = (v: string) => {
    setQuery(v);
    void search.run(v, filter());
  };

  /** Tab cycles All → Papers → Highlights → Notes → Manuscript → Actions (+ Projects on home). */
  const filterCycle = (): PaletteSection[] =>
    currentProjectId()
      ? ["papers", "highlights", "notes", "manuscript", "actions"]
      : ["papers", "highlights", "notes", "manuscript", "projects", "actions"];

  const cycleFilter = (dir: 1 | -1) => {
    const opts: Array<PaletteSection | null> = [null, ...filterCycle()];
    const at = Math.max(0, opts.indexOf(filter()));
    setFilter(opts[(at + dir + opts.length) % opts.length] ?? null);
  };

  const run = (item: PaletteItem | undefined, inEditor: boolean) => {
    if (!item) return;
    props.close();
    runPaletteItem(item, { inEditor });
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const n = flat().length;
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        if (n) setSelected((i) => Math.min(n - 1, i + 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        if (n) setSelected((i) => Math.max(0, i - 1));
        break;
      case "Enter":
        if (e.isComposing) return;
        e.preventDefault();
        e.stopPropagation();
        run(flat()[selected()], e.metaKey || e.ctrlKey);
        break;
      case "Tab":
        e.preventDefault();
        cycleFilter(e.shiftKey ? -1 : 1);
        break;
      case "Backspace":
        if (filter() && input.selectionStart === 0 && input.selectionEnd === 0) setFilter(null);
        break;
    }
  };

  const count = () => {
    const r = search.results();
    if (!r || !query().trim()) return "";
    return tn("shell.palette.count", r.total);
  };

  return (
    <div class={s.palette}>
      <div class={s.query}>
        <Search size={18} class={s.queryIcon} />
        <Show when={filter()}>
          {(f) => (
            <button
              type="button"
              tabindex="-1"
              class={s.filter}
              onClick={() => setFilter(null)}
              title={t("shell.palette.removeFilter")}
            >
              {paletteSection(f())?.label ?? f()}
            </button>
          )}
        </Show>
        <input
          ref={input}
          class={s.input}
          type="text"
          value={query()}
          placeholder={t("shell.palette.searchPlaceholder")}
          aria-label={t("shell.palette.searchLabel")}
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-activedescendant={flat().length ? `palette-row-${selected()}` : undefined}
          spellcheck={false}
          autocomplete="off"
          data-autofocus
          onInput={(e) => onInput(e.currentTarget.value)}
          onKeyDown={onKeyDown}
        />
        <span class={s.count} aria-live="polite">
          {count()}
        </span>
        <button type="button" tabindex="-1" class={s.esc} onClick={() => props.close()} aria-label={t("shell.palette.close")}>
          <Kbd keys="esc" variant="small" />
        </button>
      </div>

      <div ref={list} id="palette-results" class={s.results} role="listbox" aria-label={t("shell.palette.resultsLabel")}>
        <Swap key={resultKey()} class={s.resultsSwap}>
          {() => (
            <Show
              when={flat().length > 0}
              fallback={
                <Show when={search.loaded()}>
                  <div class={s.empty}>
                    {search.error()
                      ? t("shell.palette.failed", { message: search.error()! })
                      : t("shell.palette.noResults", { query: query().trim() })}
                  </div>
                </Show>
              }
            >
              <For each={groups()}>
                {(g, gi) => (
                  <div class={s.group} role="group" aria-label={g.label}>
                    <div class={gi() === 0 ? s.eyebrowFirst : s.eyebrow}>
                      <span class={s.eyebrowText}>{g.label}</span>
                    </div>
                    <For each={g.items}>
                      {(item) => {
                        const i = () => indexOf(item);
                        const isSel = () => i() === selected();
                        const Row = paletteSection(item.section)?.Row ?? DefaultRow;
                        return (
                          <div
                            id={`palette-row-${i()}`}
                            data-index={i()}
                            role="option"
                            aria-selected={isSel()}
                            class={item.subtitle ? s.row2 : s.row1}
                            classList={{ [s.selected!]: isSel() }}
                            onPointerMove={() => !isSel() && setSelected(i())}
                            onClick={(e) => run(item, e.metaKey || e.ctrlKey)}
                          >
                            <Row item={item} selected={isSel()} />
                          </div>
                        );
                      }}
                    </For>
                  </div>
                )}
              </For>
            </Show>
          )}
        </Swap>
      </div>

      <div class={s.footer}>
        <span class={s.hint}>
          <span class={s.hintKey}>↑↓</span> {t("shell.palette.hint.navigate")}
        </span>
        <span class={s.hint}>
          <span class={s.hintKey}>{KEY_LABELS.enter}</span> {t("shell.palette.hint.open")}
        </span>
        <span class={s.hint}>
          <span class={s.hintKey}>{KEY_LABELS.modEnter}</span> {t("shell.palette.hint.openInEditor")}
        </span>
        <span class={s.spacer} />
        <span class={s.hint}>
          <span class={s.hintKey}>{t("shell.palette.key.tab")}</span> {t("shell.palette.hint.filter")}
        </span>
      </div>
    </div>
  );
}
