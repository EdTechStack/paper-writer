/**
 * Help › Keyboard Shortcuts (⌥⌘K, artboard 12A; Alt+K, 16D on a PC). Every bound row comes from
 * `keyboardMap.ts`, so the sheet can never list a shortcut that does not work;
 * editor-owned rows carry their own keys. Searchable, two columns, one sheet
 * style with 00C/06A.
 */
import { createSignal, For, Show } from "solid-js";
import { Button } from "~/components/Button";
import { Eyebrow } from "~/components/Eyebrow";
import { SearchField } from "~/components/SearchField";
import { Sheet } from "~/components/Sheet";
import { t } from "~/i18n";
import { KeyText } from "~/components/Kbd";
import { isMac } from "~/lib/platform";
import { SHORTCUTS, filterShortcutColumns } from "./shortcuts";
import s from "./KeyboardShortcutsSheet.module.css";

const [open, setOpen] = createSignal(false);
const [query, setQuery] = createSignal("");

export function openShortcuts() {
  setQuery("");
  setOpen(true);
}

export function closeShortcuts() {
  setOpen(false);
}

export function ShortcutsSheet() {
  const columns = () => filterShortcutColumns(query());
  const placeholder = () => {
    const quickOpen = SHORTCUTS["go.quick-open"];
    return quickOpen ? t("shell.shortcuts.search", { quickOpen }) : t("shell.shortcuts.searchPlain");
  };
  return (
    <Sheet
      open={open()}
      onClose={closeShortcuts}
      width={isMac ? 680 : 820}
      top="48px"
      labelledBy="shortcuts-title"
      closeOnScrim
    >
      <div class={s.body}>
        <header class={s.header}>
          <Eyebrow class={s.eyebrow}>{t("shell.shortcuts.eyebrow")}</Eyebrow>
          <h2 id="shortcuts-title" class={s.title}>
            {t("shell.shortcuts.title")}
          </h2>
        </header>
        <div class={s.searchRow}>
          <SearchField
            variant="sheet"
            class={s.search}
            placeholder={placeholder()}
            value={query()}
            onInput={(v) => setQuery(v)}
            inputRef={(el) => queueMicrotask(() => el.focus())}
          />
        </div>
        <Show
          when={columns().length > 0}
          fallback={
            <p class={s.empty} aria-live="polite">
              {t("shell.shortcuts.empty", { query: query().trim() })}
            </p>
          }
        >
          <div class={s.columns} data-shortcuts-scroll>
            <For each={columns()}>
              {(column) => (
                <div class={s.column}>
                  <For each={column}>
                    {(group) => (
                      <section class={s.group} aria-labelledby={`shortcuts-${group.group}`}>
                        <Eyebrow as="h3" id={`shortcuts-${group.group}`} class={s.groupTitle}>
                          {group.title}
                        </Eyebrow>
                        <For each={group.rows}>
                          {(row) => (
                            <div class={s.row} data-shortcut={row.id}>
                              <span class={s.label}>{row.label}</span>
                              <span class={s.keys}>
                                <For each={row.keys}>
                                  {(key) =>
                                    key === "–" ? (
                                      <span class={s.dash}>–</span>
                                    ) : (
                                      <kbd class={s.key}>
                                        <KeyText label={key} />
                                      </kbd>
                                    )
                                  }
                                </For>
                              </span>
                            </div>
                          )}
                        </For>
                      </section>
                    )}
                  </For>
                </div>
              )}
            </For>
          </div>
        </Show>
        <footer class={s.footer}>
          <span class={s.hint}>{t("shell.shortcuts.hint")}</span>
          <Button variant="primary" size={30} onClick={closeShortcuts}>
            {t("shell.shortcuts.done")}
          </Button>
        </footer>
      </div>
    </Sheet>
  );
}
