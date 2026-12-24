/**
 * ⌘F search panel in the glass popover material (floating at the top right of
 * the editor instead of CodeMirror's default form bar). Find, replace, case /
 * regex / whole-word toggles, ↩ next, ⇧↩ previous, Esc closes.
 */
import { t } from "~/i18n";
import {
  closeSearchPanel,
  findNext,
  findPrevious,
  getSearchQuery,
  replaceAll,
  replaceNext,
  SearchQuery,
  setSearchQuery,
} from "@codemirror/search";
import type { EditorView, Panel, ViewUpdate } from "@codemirror/view";
import { KEY_LABELS } from "~/shell/keyboardMap";

function el<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string> = {}, text?: string) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (text) e.textContent = text;
  return e;
}

const ICONS = {
  prev: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7.5 6 4.5l3 3"/></svg>',
  next: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4.5 6 7.5l3-3"/></svg>',
  close:
    '<svg width="10" height="10" viewBox="0 0 8 8" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"><path d="M1 1l6 6M7 1L1 7"/></svg>',
};

export function createSearchPanel(view: EditorView): Panel {
  const dom = el("div", { class: "tw-search", role: "search", "aria-label": t("write.search.findInFile") });
  const findRow = el("div", { class: "tw-search-row" });
  const replaceRow = el("div", { class: "tw-search-row" });
  const find = el("input", {
    class: "tw-search-input",
    placeholder: "Find",
    "aria-label": "Find",
    "main-field": "true",
    spellcheck: "false",
  }) as HTMLInputElement;
  const replace = el("input", {
    class: "tw-search-input",
    placeholder: "Replace",
    "aria-label": "Replace",
    spellcheck: "false",
  }) as HTMLInputElement;
  const count = el("span", { class: "tw-search-count", "aria-live": "polite" });

  const toggle = (label: string, title: string) => {
    const b = el("button", { type: "button", class: "tw-search-toggle", title, "aria-pressed": "false" }, label);
    return b;
  };
  const caseBtn = toggle("Aa", "Match case");
  const wordBtn = toggle("W", "Whole word");
  const reBtn = toggle(".*", "Regular expression");
  const iconBtn = (svg: string, title: string) => {
    const b = el("button", { type: "button", class: "tw-search-icon", title, "aria-label": title });
    b.innerHTML = svg;
    return b;
  };
  const prevBtn = iconBtn(ICONS.prev, `Previous match (${KEY_LABELS.shiftEnter})`);
  const nextBtn = iconBtn(ICONS.next, `Next match (${KEY_LABELS.enter})`);
  const closeBtn = iconBtn(ICONS.close, "Close (Esc)");
  const replaceBtn = el("button", { type: "button", class: "tw-search-text" }, "Replace");
  const allBtn = el("button", { type: "button", class: "tw-search-text" }, "All");

  findRow.append(find, caseBtn, wordBtn, reBtn, count, prevBtn, nextBtn, closeBtn);
  replaceRow.append(replace, replaceBtn, allBtn);
  dom.append(findRow, replaceRow);

  const read = () => getSearchQuery(view.state);
  const pressed = (b: HTMLElement) => b.getAttribute("aria-pressed") === "true";
  const commit = () => {
    const q = new SearchQuery({
      search: find.value,
      replace: replace.value,
      caseSensitive: pressed(caseBtn),
      wholeWord: pressed(wordBtn),
      regexp: pressed(reBtn),
    });
    if (!q.eq(read())) view.dispatch({ effects: setSearchQuery.of(q) });
  };
  const sync = () => {
    const q = read();
    if (find.value !== q.search) find.value = q.search;
    if (replace.value !== q.replace) replace.value = q.replace;
    caseBtn.setAttribute("aria-pressed", String(q.caseSensitive));
    wordBtn.setAttribute("aria-pressed", String(q.wholeWord));
    reBtn.setAttribute("aria-pressed", String(q.regexp));
    updateCount();
  };
  const updateCount = () => {
    const q = read();
    if (!q.search || !q.valid) {
      count.textContent = q.search && !q.valid ? "Invalid" : "";
      return;
    }
    let n = 0;
    const cursor = q.getCursor(view.state);
    while (!cursor.next().done && n < 1000) n++;
    count.textContent = n >= 1000 ? "999+" : String(n);
  };

  for (const b of [caseBtn, wordBtn, reBtn]) {
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.addEventListener("click", () => {
      b.setAttribute("aria-pressed", String(!pressed(b)));
      commit();
    });
  }
  find.addEventListener("input", commit);
  replace.addEventListener("input", commit);
  find.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      (e.shiftKey ? findPrevious : findNext)(view);
    }
  });
  replace.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      (e.metaKey || e.ctrlKey ? replaceAll : replaceNext)(view);
    }
  });
  dom.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeSearchPanel(view);
      view.focus();
    }
  });
  prevBtn.addEventListener("click", () => findPrevious(view));
  nextBtn.addEventListener("click", () => findNext(view));
  closeBtn.addEventListener("click", () => {
    closeSearchPanel(view);
    view.focus();
  });
  replaceBtn.addEventListener("click", () => replaceNext(view));
  allBtn.addEventListener("click", () => replaceAll(view));

  return {
    dom,
    top: true,
    mount() {
      sync();
      find.focus();
      find.select();
    },
    update(u: ViewUpdate) {
      if (u.docChanged || u.transactions.some((t) => t.effects.some((e) => e.is(setSearchQuery)))) sync();
    },
  };
}
