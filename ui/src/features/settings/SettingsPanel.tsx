/**
 * 10A Settings panel content (the 980×680 window, scrim and close circle are
 * the shell's `SettingsHost`). Left: search + PREFERENCES / ACCOUNT nav.
 * Right: the selected pane, or — while searching — every pane's matching rows.
 */
import { createEffect, createSignal, For, on, onMount, Show, untrack, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { updateReady } from "~/features/updates/store";
import { SearchField, SidebarItem, SidebarSection } from "~/components";
import type { SlotContentProps } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { createSettingsSearch, SPane } from "./SettingsSearch";
import { isPaneId, PANE_ORDER, paneSpec, type PaneId } from "./panes";
import { consumeSettingsScrollEnd, loadSettings, settingsLoaded } from "./store";
import { t } from "~/i18n";
import s from "./SettingsPanel.module.css";

export function SettingsPanel(props: SlotContentProps<string>) {
  const [pane, setPane] = createSignal<PaneId>(untrack(() => (isPaneId(props.arg) ? props.arg : "general")));
  const [query, setQuery] = createSignal("");
  const searching = () => query().trim().length > 0;
  const search = createSettingsSearch(query);
  let content!: HTMLDivElement;
  let body!: HTMLDivElement;

  // `settings.open("account")` while already open switches panes.
  createEffect(
    on(
      () => props.arg,
      (a) => {
        if (isPaneId(a)) select(a);
      },
      { defer: true },
    ),
  );

  onMount(() => void loadSettings());
  useScreenReady(settingsLoaded);

  // 17C deep links open General scrolled to its end (Graphics row in view).
  createEffect(
    on([pane, settingsLoaded], () => {
      if (pane() !== "general" || !consumeSettingsScrollEnd()) return;
      const toEnd = () => {
        if (body) body.scrollTop = body.scrollHeight;
      };
      queueMicrotask(toEnd);
      requestAnimationFrame(toEnd);
    }),
  );

  function select(id: PaneId) {
    setQuery("");
    setPane(id);
    body?.scrollTo({ top: 0 });
  }

  const bindSearch = (el: HTMLInputElement) => {
    el.setAttribute("aria-label", "Search settings");
    el.addEventListener("keydown", (e) => {
      // Esc clears the query first; a second Esc closes the panel.
      if (e.key === "Escape" && query()) {
        e.preventDefault();
        e.stopPropagation();
        setQuery("");
      }
    });
  };

  const navItem = (id: PaneId): JSX.Element => {
    const spec = paneSpec(id);
    return (
      <div class={searching() && search.hitsIn(id) === 0 ? s.dim : undefined}>
        <SidebarItem
          id={`settings:${id}`}
          ownPill
          icon={<Dynamic component={spec.icon} />}
          label={spec.label}
          selected={!searching() && pane() === id}
          dot={id === "general" && updateReady()}
          onSelect={() => select(id)}
        />
      </div>
    );
  };

  const header = () => {
    if (!searching()) {
      const spec = paneSpec(pane());
      return { title: spec.title, subtitle: spec.subtitle };
    }
    const n = search.total();
    return {
      title: "Search",
      subtitle:
        n === 0
          ? `No settings match “${query().trim()}”.`
          : `${n} ${n === 1 ? "setting matches" : "settings match"} “${query().trim()}”.`,
    };
  };

  return (
    <search.Provider>
      <div class={s.panel}>
        <nav class={s.nav} aria-label={t("shell.settings.label")}>
          <SearchField
            placeholder={t("shell.settings.search")}
            value={query()}
            onInput={setQuery}
            inputRef={bindSearch}
          />
          <SidebarSection title={t("shell.settings.preferences")}>
            <For each={PANE_ORDER.filter((id) => paneSpec(id).group === "preferences")}>{navItem}</For>
          </SidebarSection>
          <SidebarSection title={t("shell.settings.account")}>
            <For each={PANE_ORDER.filter((id) => paneSpec(id).group === "account")}>{navItem}</For>
          </SidebarSection>
        </nav>
        <div ref={content} class={s.content} tabindex="-1" data-autofocus>
          <div class={s.header}>
            <h2 class={s.title}>{header().title}</h2>
            <p class={s.subtitle}>{header().subtitle}</p>
          </div>
          <div ref={body} class={s.body}>
            <Show
              when={searching()}
              fallback={
                <Show when={pane()} keyed>
                  {(id) => (
                    <SPane id={id}>
                      <Dynamic component={paneSpec(id).component} />
                    </SPane>
                  )}
                </Show>
              }
            >
              <For each={PANE_ORDER}>
                {(id) => (
                  <SPane id={id}>
                    <div class={s.paneHeading}>{paneSpec(id).label}</div>
                    <Dynamic component={paneSpec(id).component} />
                  </SPane>
                )}
              </For>
            </Show>
          </div>
        </div>
      </div>
    </search.Provider>
  );
}
