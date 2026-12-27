/**
 * ⌘P Open Quickly (Issue 2b §B4): the ⌘K palette's glass sheet and row look
 * (00F) with a fuzzy file switcher. Chapters first, then every other project
 * file; ↑↓ move, ↩ opens in the editor, Esc closes.
 */
import { createEffect, createMemo, createSignal, For, on, onMount, Show } from "solid-js";
import { Kbd } from "~/components";
import { Sheet } from "~/components/Sheet";
import { Doc, Pencil, SearchLarge } from "~/design/icons";
import { Matched } from "~/features/palette/Highlight";
import { t, tn } from "~/i18n";
import { call, commands, type OutlineDto, type ProjectFile } from "~/ipc/client";
import { KEY_LABELS, SHORTCUTS } from "~/shell/shortcuts";
import { openInEditor } from "./nav";
import { quickOpen, quickOpenItems, quickOpenProject, rankQuickOpen, type QuickOpenItem } from "./quickOpenModel";
import s from "~/features/palette/CommandPalette.module.css";

export function QuickOpenHost() {
  return (
    <Sheet
      open={!!quickOpenProject()}
      onClose={quickOpen.close}
      width={680}
      material="glass"
      scrim="light"
      top="var(--palette-top)"
      label={t("write.quickOpen.title")}
      closeOnScrim
    >
      <Show when={quickOpenProject()} keyed>
        {(pid) => <QuickOpen projectId={pid} />}
      </Show>
    </Sheet>
  );
}

function QuickOpen(props: { projectId: string }) {
  const [files, setFiles] = createSignal<ProjectFile[] | null>(null);
  const [outline, setOutline] = createSignal<OutlineDto | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  let input!: HTMLInputElement;
  let list!: HTMLDivElement;

  onMount(() => {
    input.focus({ preventScroll: true });
    void (async () => {
      const [f, o] = await Promise.all([call(commands.docListFiles(props.projectId)), call(commands.outlineGet(props.projectId))]);
      if (o.ok) setOutline(o.data);
      if (f.ok) setFiles(f.data);
      else setError(f.error.message);
    })();
  });

  const items = createMemo(() => quickOpenItems(files() ?? [], outline()));
  const groups = createMemo(() => rankQuickOpen(items(), query()));
  const flat = createMemo(() => groups().flatMap((g) => g.items));
  createEffect(on(flat, () => setSelected(0), { defer: true }));
  createEffect(
    on(selected, (i) => list?.querySelector<HTMLElement>(`[data-index="${i}"]`)?.scrollIntoView?.({ block: "nearest" })),
  );

  const run = (item: QuickOpenItem | undefined) => {
    if (!item) return;
    quickOpen.close();
    openInEditor({ path: item.path }, props.projectId);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const n = flat().length;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (n) setSelected((i) => Math.min(n - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (n) setSelected((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      e.stopPropagation();
      run(flat()[selected()]);
    }
  };

  const count = () => {
    if (!files() || !query().trim()) return "";
    const n = flat().length;
    return tn("write.quickOpen.files", n);
  };

  return (
    <div class={s.palette}>
      <div class={s.query}>
        <SearchLarge class={s.queryIcon} />
        <input
          ref={input}
          class={s.input}
          type="text"
          value={query()}
          placeholder={t("write.quickOpen.placeholder")}
          aria-label={t("write.quickOpen.title")}
          role="combobox"
          aria-expanded="true"
          aria-controls="quick-open-results"
          aria-activedescendant={flat().length ? `quick-open-row-${selected()}` : undefined}
          spellcheck={false}
          autocomplete="off"
          data-autofocus
          onInput={(e) => setQuery(e.currentTarget.value)}
          onKeyDown={onKeyDown}
        />
        <span class={s.count} aria-live="polite">
          {count()}
        </span>
        <button type="button" tabindex="-1" class={s.esc} onClick={quickOpen.close} aria-label={t("common.close")}>
          <Kbd keys="esc" variant="small" />
        </button>
      </div>

      <div ref={list} id="quick-open-results" class={s.results} role="listbox" aria-label={t("write.quickOpen.filesLabel")}>
        <Show
          when={flat().length > 0}
          fallback={
            <Show when={files() || error()}>
              <div class={s.empty}>{error() ? t("write.quickOpen.failed", { message: error()! }) : t("write.quickOpen.noMatches", { query: query().trim() })}</div>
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
                    const i = () => flat().indexOf(item);
                    const isSel = () => i() === selected();
                    return (
                      <div
                        id={`quick-open-row-${i()}`}
                        data-index={i()}
                        role="option"
                        aria-selected={isSel()}
                        class={s.row2}
                        classList={{ [s.selected!]: isSel() }}
                        onPointerMove={() => !isSel() && setSelected(i())}
                        onClick={() => run(item)}
                      >
                        <span class={s.icon}>{item.chapter !== null ? <Pencil size={18} /> : <Doc size={18} />}</span>
                        <span class={s.text}>
                          <span class={s.titleStrong}>
                            <Show when={item.chapter !== null}>{`${item.chapter}  `}</Show>
                            <Matched text={item.title} matches={item.matches} class={s.hit} />
                          </span>
                          <span class={s.subtitle}>{item.path}</span>
                        </span>
                        <span class={s.trailing}>
                          <Show when={isSel()}>
                            <span class={s.enter}>{t("write.quickOpen.open")} {KEY_LABELS.enter}</span>
                          </Show>
                        </span>
                      </div>
                    );
                  }}
                </For>
              </div>
            )}
          </For>
        </Show>
      </div>

      <div class={s.footer}>
        <span class={s.hint}>
          <span class={s.hintKey}>↑↓</span> {t("write.quickOpen.navigate")}
        </span>
        <span class={s.hint}>
          <span class={s.hintKey}>{KEY_LABELS.enter}</span> {t("write.quickOpen.open")}
        </span>
        <span class={s.spacer} />
        <Show when={SHORTCUTS["go.quick-open"]}>
          {(key) => (
            <span class={s.hint}>
              <span class={s.hintKey}>{key()}</span> {t("write.quickOpen.title")}
            </span>
          )}
        </Show>
      </div>
    </div>
  );
}
