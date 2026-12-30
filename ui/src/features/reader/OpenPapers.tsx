import { t } from "~/i18n";
import { KEY_LABELS, SHORTCUTS } from "~/shell/shortcuts";
/**
 * Several papers open in the reader (3b §B2, 02A/02C): the title becomes a
 * popup ("Open papers · N", one row per paper with its page, "Opened together
 * from the Library", ⌃⇥ next · ⌘W close). The old "‹ 1 of N ›" stepper is gone
 * (05a rule 8); the list itself lives in `api.ts` (`openPapers`).
 */
import { For, onCleanup, Show } from "solid-js";
import { Popover } from "~/components";
import { authorYear } from "./ReaderView";
import { openList, savedView, switchPaper } from "./api";
import { acquirePaperStore } from "./store";
import s from "./Reader.module.css";

const paperKeys = () => {
  const next = KEY_LABELS.nextPaper;
  const close = SHORTCUTS["window.close"];
  if (next && close) return t("research.nextWClose", { nextPaper: next, closeWindow: close });
  if (next) return t("research.nextOnly", { nextPaper: next });
  if (close) return t("research.closeOnly", { closeWindow: close });
  return "";
};

export function OpenPapersMenu(props: { open: boolean; anchor: HTMLElement | undefined; current: string; currentPage: number; onClose: () => void }) {
  const list = () => openList();
  return (
    <Popover open={props.open && !!list()} onClose={props.onClose} anchor={props.anchor!} placement="bottom-start" material="glass" width={384} role="menu" label={t("research.openPapers")}>
      <div class={s.openMenu}>
        <div class={s.openHeader}>{t("research.openPapers2")} {list()?.citekeys.length ?? 0}</div>
        <For each={list()?.citekeys ?? []}>
          {(key) => {
            const { store, release } = acquirePaperStore(list()!.projectId, key);
            onCleanup(release);
            const d = () => store.detail().data;
            const page = () => (key === props.current ? null : (savedView(key)?.page ?? d()?.reading.page ?? 0));
            return (
              <button
                type="button"
                role="menuitemradio"
                aria-checked={key === props.current}
                class={s.openRow}
                classList={{ [s.openRowOn!]: key === props.current }}
                onClick={() => {
                  props.onClose();
                  switchPaper(key);
                }}
              >
                <span class={s.openThumb} aria-hidden="true">
                  <i />
                  <i />
                  <i classList={{ [s.openThumbHl!]: key === props.current }} />
                  <i />
                </span>
                <span class={s.openText}>
                  <span class={s.openTitle}>{d()?.row.title ?? key}</span>
                  <span class={s.openMeta}>
                    <Show when={d()} fallback={`@${key}`}>
                      {(dd) => (
                        <>
                          {authorYear(dd())}
                          <Show when={dd().page_count}>
                            {(n) => ` · page ${(page() ?? props.currentPage) + 1} of ${n()}`}
                          </Show>
                        </>
                      )}
                    </Show>
                  </span>
                </span>
                <svg class={s.openCheck} width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
                  <path d="M3 7.3l2.6 2.6L11 4.3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </button>
            );
          }}
        </For>
        <div class={s.openFooter}>
          <span>{list()?.origin ?? ""}</span>
          <Show when={paperKeys()}>{(hint) => <span class={s.openKeys}>{hint()}</span>}</Show>
        </div>
      </div>
    </Popover>
  );
}
