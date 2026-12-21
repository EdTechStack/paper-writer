/**
 * Docs search (Pagefind, fully in the browser). Used by the docs header
 * (variant="button", ⌘K dialog) and the downloads section (variant="field",
 * inline results panel directly under the field).
 * Pagefind is loaded on first focus/open; overlays use the app's popover/sheet springs.
 */
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { animate, type AnimationPlaybackControls } from "motion";
import styles from "./Search.module.css";
import {
  mapSearchResults,
  normalizeBase,
  stepResultIndex,
  type PagefindRecord,
  type SearchResult,
} from "./search-logic";

export type SearchProps = {
  /** "field" = the wide inline input (downloads), "button" = the docs header pill with ⌘K. */
  variant: "field" | "button";
  placeholder?: string;
};

type PagefindModule = {
  options?: (options: { baseUrl?: string }) => Promise<void> | void;
  search: (query: string) => Promise<{ results: Array<{ data: () => Promise<PagefindRecord> }> }>;
};

/** ui/src/design/motion/core.ts -> spring.sheet, spring.snappy, fade.base, REDUCED */
const SPRING_SHEET = { type: "spring", bounce: 0, duration: 0.42 } as const;
const SPRING_SNAPPY = { type: "spring", bounce: 0, duration: 0.25 } as const;
const FADE_BASE = { duration: 0.2, ease: "easeOut" } as const;
const REDUCED = { duration: 0.15, ease: "easeOut" } as const;

const prefersReducedMotion = () =>
  window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

/** Keep an active result inside a scrollable results list without scrolling the page. */
function keepResultVisible(container: HTMLElement, item: HTMLElement) {
  const box = container.getBoundingClientRect();
  const rect = item.getBoundingClientRect();
  if (rect.top < box.top) container.scrollTop -= box.top - rect.top + 6;
  else if (rect.bottom > box.bottom) container.scrollTop += rect.bottom - box.bottom + 6;
}

const SearchIcon = (props: { class?: string }) => (
  <svg class={props.class} width="14" height="14" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
    <circle cx="10.5" cy="10.5" r="7" fill="none" stroke="#86868B" stroke-width="2.4" />
    <path d="M16 16l5.5 5.5" fill="none" stroke="#86868B" stroke-width="2.4" stroke-linecap="round" />
  </svg>
);

const ClearIcon = () => (
  <svg width="12" height="12" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
    <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
  </svg>
);

export default function Search(props: SearchProps) {
  const base = normalizeBase(import.meta.env.BASE_URL ?? "/paper-writer/");
  const [open, setOpen] = createSignal(false);
  const [inlineOpen, setInlineOpen] = createSignal(false);
  const [query, setQuery] = createSignal("");
  const [results, setResults] = createSignal<SearchResult[]>([]);
  const [active, setActive] = createSignal(0);
  const [loading, setLoading] = createSignal(false);
  const [searched, setSearched] = createSignal(false);
  const [failed, setFailed] = createSignal(false);

  let panel: HTMLDivElement | undefined;
  let scrim: HTMLDivElement | undefined;
  let dialogInput: HTMLInputElement | undefined;
  let fieldRoot: HTMLDivElement | undefined;
  let fieldInput: HTMLInputElement | undefined;
  let inlinePanel: HTMLDivElement | undefined;
  let dialogResults: HTMLDivElement | undefined;
  let lastFocus: HTMLElement | null = null;
  let previousOverflow = "";
  let debounceTimer: number | undefined;
  let searchSeq = 0;
  let pagefindPromise: Promise<PagefindModule> | null = null;
  let enterAnimation: AnimationPlaybackControls | undefined;

  const loadPagefind = (): Promise<PagefindModule> => {
    if (!pagefindPromise) {
      const path = `${base}pagefind/pagefind.js`;
      pagefindPromise = import(/* @vite-ignore */ path)
        .then(async (mod: unknown) => {
          const imported = mod as { default?: PagefindModule } & PagefindModule;
          const pagefind = imported.default ?? imported;
          if (pagefind.options) await pagefind.options({ baseUrl: base });
          return pagefind;
        })
        .catch((error) => {
          pagefindPromise = null;
          throw error;
        });
    }
    return pagefindPromise;
  };

  const animateDialogOpen = () => {
    const reduced = prefersReducedMotion();
    enterAnimation?.stop();
    if (scrim) animate(scrim, { opacity: [0, 1] }, reduced ? REDUCED : FADE_BASE);
    if (panel) {
      if (reduced) {
        enterAnimation = animate(panel, { opacity: [0, 1] }, REDUCED);
      } else {
        enterAnimation = animate(panel, { opacity: [0, 1], scale: [0.96, 1], y: [8, 0] }, SPRING_SHEET);
      }
    }
  };

  const animateInlineOpen = (el: HTMLElement) => {
    enterAnimation?.stop();
    if (prefersReducedMotion()) {
      enterAnimation = animate(el, { opacity: [0, 1] }, REDUCED);
    } else {
      enterAnimation = animate(el, { opacity: [0, 1], scale: [0.98, 1], y: [-4, 0] }, SPRING_SNAPPY);
    }
  };

  const openDialog = (trigger?: HTMLElement) => {
    if (open()) return;
    const current = trigger ?? document.activeElement;
    lastFocus = current instanceof HTMLElement ? current : null;
    previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    setQuery("");
    setResults([]);
    setActive(0);
    setSearched(false);
    setFailed(false);
    setLoading(false);
    setOpen(true);
    void loadPagefind().catch(() => {});
    queueMicrotask(() => {
      animateDialogOpen();
      dialogInput?.focus();
    });
  };

  const closeDialog = (restoreFocus = true) => {
    if (!open()) return;
    if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
    debounceTimer = undefined;
    searchSeq++;
    enterAnimation?.stop();
    document.body.style.overflow = previousOverflow;
    setOpen(false);
    setQuery("");
    setResults([]);
    setActive(0);
    setSearched(false);
    setFailed(false);
    setLoading(false);
    if (restoreFocus && lastFocus && lastFocus.isConnected) {
      lastFocus.focus();
    }
    lastFocus = null;
  };

  // ── Inline field (downloads): results panel in the page, no dialog ─────────
  const resetResults = () => {
    setResults([]);
    setActive(0);
    setSearched(false);
    setFailed(false);
    setLoading(false);
  };

  const showInline = () => {
    if (!inlineOpen()) setInlineOpen(true);
  };

  const closeInline = () => {
    if (!inlineOpen()) return;
    if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
    debounceTimer = undefined;
    searchSeq++;
    enterAnimation?.stop();
    setInlineOpen(false);
    resetResults();
  };

  const clearField = () => {
    if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
    debounceTimer = undefined;
    searchSeq++;
    setQuery("");
    closeInline();
    resetResults();
    fieldInput?.focus();
  };

  // ── Search ──────────────────────────────────────────────────────────────────
  const runSearch = async (value: string) => {
    const q = value.trim();
    const seq = ++searchSeq;
    if (!q) {
      resetResults();
      return;
    }
    setLoading(true);
    setFailed(false);
    try {
      const pagefind = await loadPagefind();
      const response = await pagefind.search(q);
      const records = await Promise.all(response.results.slice(0, 12).map((result) => result.data()));
      if (seq !== searchSeq) return;
      setResults(mapSearchResults(records, base));
      setActive(0);
      setSearched(true);
      setLoading(false);
      queueMicrotask(() => {
        if (!inlineOpen()) return;
        if (inlinePanel) inlinePanel.scrollTop = 0;
        if (dialogResults) dialogResults.scrollTop = 0;
      });
    } catch {
      if (seq !== searchSeq) return;
      setResults([]);
      setActive(0);
      setSearched(true);
      setFailed(true);
      setLoading(false);
    }
  };

  const scheduleSearch = (value: string) => {
    if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
    debounceTimer = window.setTimeout(() => void runSearch(value), 80);
  };

  const onDialogQuery = (value: string) => {
    setQuery(value);
    scheduleSearch(value);
  };

  const onFieldQuery = (value: string) => {
    setQuery(value);
    if (!value.trim()) {
      if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
      debounceTimer = undefined;
      searchSeq++;
      setInlineOpen(false);
      resetResults();
      return;
    }
    showInline();
    scheduleSearch(value);
  };

  const onFieldFocus = () => {
    void loadPagefind().catch(() => {});
    if (!query().trim()) return;
    showInline();
    if (!searched()) void runSearch(query());
  };

  const selectActive = (next: number) => {
    setActive(next);
    queueMicrotask(() => {
      const container = inlineOpen() ? inlinePanel : open() ? dialogResults : undefined;
      if (!container) return;
      const item = container.querySelector<HTMLElement>('[data-active="true"]');
      if (item) keepResultVisible(container, item);
    });
  };

  const stepActive = (delta: 1 | -1) => {
    const count = results().length;
    if (count === 0) return;
    selectActive(stepResultIndex(active(), count, delta));
  };

  const goTo = (result: SearchResult | undefined) => {
    if (!result) return;
    const href = result.href;
    if (open()) closeDialog(false);
    if (inlineOpen()) closeInline();
    const routed = document.querySelector('meta[name="astro-view-transitions-enabled"]');
    if (routed) {
      void import("astro:transitions/client")
        .then(({ navigate }) => navigate(href))
        .catch(() => window.location.assign(href));
    } else {
      window.location.assign(href);
    }
  };

  const onDialogKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      closeDialog();
      return;
    }
    if (event.key === "Tab" && panel) {
      const focusable = Array.from(
        panel.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), input:not([disabled])'),
      ).filter((el) => el.offsetParent !== null || el === dialogInput);
      if (focusable.length === 0) return;
      const first = focusable[0]!;
      const last = focusable[focusable.length - 1]!;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
  };

  const onFieldKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      if (inlineOpen()) {
        event.preventDefault();
        event.stopPropagation();
        closeInline();
      }
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!inlineOpen()) {
        if (query().trim()) {
          event.preventDefault();
          showInline();
          if (!searched()) void runSearch(query());
        }
        return;
      }
      event.preventDefault();
      stepActive(event.key === "ArrowDown" ? 1 : -1);
      return;
    }
    if (event.key === "Enter" && inlineOpen() && results().length > 0) {
      event.preventDefault();
      goTo(results()[active()]);
    }
  };

  const onDocumentPointerDown = (event: PointerEvent) => {
    if (!inlineOpen() || !fieldRoot) return;
    const target = event.target;
    if (target instanceof Node && fieldRoot.contains(target)) return;
    closeInline();
  };

  onMount(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        if (!open()) openDialog();
        else dialogInput?.focus();
      } else if (open() && event.key === "Escape") {
        event.preventDefault();
        closeDialog();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    document.addEventListener("pointerdown", onDocumentPointerDown, true);
    onCleanup(() => {
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onDocumentPointerDown, true);
      if (debounceTimer !== undefined) window.clearTimeout(debounceTimer);
      enterAnimation?.stop();
      if (open()) document.body.style.overflow = previousOverflow;
    });
  });

  const activeResult = () => results()[active()];

  return (
    <>
      <Show
        when={props.variant === "button"}
        fallback={
          <div ref={fieldRoot} class={styles.field} data-search="field" data-open={inlineOpen() ? "true" : undefined}>
            <SearchIcon class={styles.fieldIcon} />
            <input
              ref={fieldInput}
              class={styles.fieldInput}
              type="text"
              role="combobox"
              aria-label={props.placeholder ?? "Search the docs"}
              aria-expanded={inlineOpen()}
              aria-controls="downloads-search-results"
              aria-autocomplete="list"
              aria-activedescendant={
                inlineOpen() && results().length > 0 ? `downloads-search-option-${active()}` : undefined
              }
              placeholder={props.placeholder ?? "Search the docs"}
              value={query()}
              autocomplete="off"
              spellcheck={false}
              onFocus={onFieldFocus}
              onClick={() => {
                if (query().trim() && !inlineOpen()) onFieldFocus();
              }}
              onInput={(event) => onFieldQuery(event.currentTarget.value)}
              onKeyDown={onFieldKeyDown}
            />
            <Show when={query().length > 0}>
              <button
                type="button"
                class={styles.clearButton}
                aria-label="Clear search"
                onClick={clearField}
              >
                <ClearIcon />
              </button>
            </Show>

            <Show when={inlineOpen()}>
              <div
                ref={(el) => {
                  inlinePanel = el;
                  animateInlineOpen(el);
                }}
                id="downloads-search-results"
                class={styles.popover}
                role="listbox"
                aria-label="Search results"
              >
                <Show when={loading()}>
                  <p class={styles.status}>Searching…</p>
                </Show>
                <Show when={!loading() && failed()}>
                  <p class={styles.status}>Search isn’t available right now. Try again after the site is built.</p>
                </Show>
                <Show when={!loading() && !failed() && searched() && results().length === 0}>
                  <p class={styles.status}>No pages match “{query().trim()}”.</p>
                </Show>
                <Show when={!loading() && !failed() && results().length > 0}>
                  <For each={results()}>
                    {(result, index) => (
                      <a
                        id={`downloads-search-option-${index()}`}
                        class={styles.result}
                        data-active={index() === active() ? "true" : undefined}
                        role="option"
                        aria-selected={index() === active()}
                        href={result.href}
                        onMouseEnter={() => setActive(index())}
                        onClick={() => closeInline()}
                      >
                        <span class={styles.resultTitle}>{result.title}</span>
                        <span class={styles.resultExcerpt} innerHTML={result.excerpt} />
                      </a>
                    )}
                  </For>
                </Show>
              </div>
            </Show>
          </div>
        }
      >
        <button
          type="button"
          class={styles.trigger}
          data-search="button"
          aria-haspopup="dialog"
          onClick={(event) => openDialog(event.currentTarget)}
        >
          <SearchIcon />
          <span class={styles.placeholder}>{props.placeholder ?? "Search the docs"}</span>
          <kbd class={styles.kbd}>⌘K</kbd>
        </button>
      </Show>

      <Show when={open()}>
        <div
          ref={scrim}
          class={styles.scrim}
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) closeDialog();
          }}
          onKeyDown={onDialogKeyDown}
        >
          <div
            ref={panel}
            class={styles.dialog}
            role="dialog"
            aria-modal="true"
            aria-labelledby="docs-search-title"
          >
            <h2 id="docs-search-title" class="sr-only">Search the docs</h2>
            <div class={styles.searchRow}>
              <SearchIcon class={styles.dialogIcon} />
              <input
                ref={dialogInput}
                class={styles.input}
                type="text"
                value={query()}
                placeholder="Search the docs"
                aria-label="Search the docs"
                aria-controls="docs-search-results"
                autocomplete="off"
                spellcheck={false}
                onInput={(event) => onDialogQuery(event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                    event.preventDefault();
                    stepActive(event.key === "ArrowDown" ? 1 : -1);
                  } else if (event.key === "Enter") {
                    if (results().length > 0) {
                      event.preventDefault();
                      goTo(activeResult());
                    }
                  }
                }}
              />
              <button type="button" class={styles.escButton} aria-label="Close search" onClick={() => closeDialog()}>
                Esc
              </button>
            </div>

            <div ref={dialogResults} id="docs-search-results" class={styles.results} role="listbox" aria-label="Search results">
              <Show when={loading()}>
                <p class={styles.status}>Searching…</p>
              </Show>
              <Show when={!loading() && failed()}>
                <p class={styles.status}>Search isn’t available right now. Try again after the site is built.</p>
              </Show>
              <Show when={!loading() && !failed() && searched() && results().length === 0}>
                <p class={styles.status}>No pages match “{query()}”.</p>
              </Show>
              <Show when={!loading() && !failed() && !searched()}>
                <p class={styles.status}>Type to search the docs.</p>
              </Show>
              <Show when={!loading() && !failed() && results().length > 0}>
                <For each={results()}>
                  {(result, index) => (
                    <a
                      class={styles.result}
                      data-active={index() === active() ? "true" : undefined}
                      role="option"
                      aria-selected={index() === active()}
                      href={result.href}
                      onMouseEnter={() => setActive(index())}
                      onClick={() => goTo(result)}
                    >
                      <span class={styles.resultTitle}>{result.title}</span>
                      <span class={styles.resultExcerpt} innerHTML={result.excerpt} />
                    </a>
                  )}
                </For>
              </Show>
            </div>
          </div>
        </div>
      </Show>
    </>
  );
}
