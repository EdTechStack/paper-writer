/**
 * Settings › Citations & library: "Save papers from your browser" (boards 21C + side
 * states). One row per installed browser; all state comes from Rust.
 */
import { For, onCleanup, onMount, Show, createSignal } from "solid-js";
import { Menu, Popover, type MenuEntry } from "~/components";
import { Eyebrow } from "~/components/Eyebrow";
import type { BrowserConnection, BrowserId } from "~/ipc/client";
import { t } from "~/i18n";
import { now } from "~/shell/stores";
import { BrowserGlyph, CheckSmall, DotsGlyph, SpinnerRing, WarningCircle } from "./icons";
import { lastUsedWhen } from "./format";
import {
  busy,
  clearNotices,
  connectBrowser,
  connections,
  consumeRowMenu,
  continueSetup,
  disconnectBrowser,
  isBusy,
  loadConnections,
  loadError,
  notices,
  rowError,
} from "./store";
import s from "./BrowserSection.module.css";

const NAME_KEY: Record<BrowserId, "browser.name.chrome" | "browser.name.edge" | "browser.name.search"> = {
  chrome: "browser.name.chrome",
  edge: "browser.name.edge",
  search: "browser.name.search",
};

export function browserDisplayName(id: BrowserId): string {
  return t(NAME_KEY[id]);
}

function Row(props: { browser: BrowserConnection; menuFor: BrowserId | null; setMenuFor: (id: BrowserId | null) => void; disabled: boolean }) {
  let more!: HTMLButtonElement;
  const b = () => props.browser;
  const busyNow = () => isBusy(b().id);

  const menuItems = (): MenuEntry[] => [
    { id: "again", label: t("browser.setUpAgainMenu") },
    { id: "disconnect", label: t("browser.disconnect"), tone: "danger" },
  ];

  return (
    <div class={s.row} data-browser-row={b().id}>
      <div class={s.glyph}>
        <BrowserGlyph size={16} />
      </div>
      <div class={s.text}>
        <div class={s.name}>{browserDisplayName(b().id)}</div>
        <div class={s.statusLine}>
          <Show when={b().state === "waiting"}>
            <SpinnerRing size={12} class={s.spin} />
            <span class={s.status}>{t("browser.status.waiting", { name: b().name })}</span>
          </Show>
          <Show when={b().state === "connected"}>
            <span class={s.check}>
              <CheckSmall size={12} />
            </span>
            <span class={s.status}>{t("browser.status.connected", { when: lastUsedWhen(b().last_seen, now()) })}</span>
          </Show>
          <Show when={b().state === "silent"}>
            <span class={s.warn}>
              {t(b().id === "search" ? "browser.status.silentSearch" : "browser.status.silent", {
                name: b().name,
                when: lastUsedWhen(b().last_seen, now()),
              })}
            </span>
          </Show>
          <Show when={b().state === "not-connected"}>
            <span class={s.status}>
              {notices()[b().id]
                ? t("browser.status.disconnectedNote", { name: b().name })
                : t("browser.status.notConnected")}
            </span>
          </Show>
        </div>
        <Show when={rowError(b().id)}>
          <div class={s.rowError} role="alert">
            {rowError(b().id)}
          </div>
        </Show>
      </div>

      <Show when={b().state === "not-connected"}>
        <button type="button" class={s.pill} disabled={props.disabled || busyNow()} aria-busy={busyNow()} onClick={(e) => void connectBrowser(b().id, e.currentTarget as HTMLElement)}>
          {t("browser.connect")}
        </button>
      </Show>
      <Show when={b().state === "waiting"}>
        <button type="button" class={s.pill} disabled={props.disabled || busyNow()} aria-busy={busyNow()} onClick={(e) => continueSetup(b().id, e.currentTarget as HTMLElement)}>
          {t("browser.continueSetup")}
        </button>
      </Show>
      <Show when={b().state === "silent"}>
        <button type="button" class={s.pill} disabled={props.disabled || busyNow()} aria-busy={busyNow()} onClick={(e) => void connectBrowser(b().id, e.currentTarget as HTMLElement)}>
          {t("browser.setUpAgain")}
        </button>
      </Show>
      <Show when={b().state === "connected"}>
        <button
          ref={more}
          type="button"
          class={s.more}
          disabled={props.disabled}
          aria-label={t("browser.moreOptions", { name: b().name })}
          aria-haspopup="menu"
          aria-expanded={props.menuFor === b().id}
          onClick={() => props.setMenuFor(props.menuFor === b().id ? null : b().id)}
        >
          <DotsGlyph size={14} />
        </button>
        <Popover
          open={props.menuFor === b().id}
          onClose={() => props.setMenuFor(null)}
          anchor={more}
          placement="bottom-end"
          width={210}
          material="plain"
          role="menu"
          label={t("browser.moreOptions", { name: b().name })}
        >
          <Menu
            items={menuItems()}
            label={t("browser.moreOptions", { name: b().name })}
            onClose={() => props.setMenuFor(null)}
            onSelect={(id) => {
              props.setMenuFor(null);
              if (id === "again") void connectBrowser(b().id, more);
              else if (id === "disconnect") void disconnectBrowser(b().id);
            }}
          />
        </Popover>
      </Show>
    </div>
  );
}

/** Standalone section: put it at the top of Settings › Citations & library. */
export function BrowserSection() {
  const [menuFor, setMenuFor] = createSignal<BrowserId | null>(null);

  onMount(() => {
    // A browser installed since the last look shows up when Settings opens again.
    void loadConnections(true);
    const initial = consumeRowMenu();
    if (initial) setMenuFor(initial);
  });
  onCleanup(() => clearNotices());

  const list = () => connections();

  return (
    <section class={s.section} aria-labelledby="browser-section-title">
      <div class={s.heading}>
        <Eyebrow variant="system" id="browser-section-title">
          {t("browser.section.title")}
        </Eyebrow>
        <div class={s.subtitle}>{t("browser.section.subtitle")}</div>
      </div>
      <Show when={loadError()}>
        <div class={s.sectionError} role="alert">
          {loadError()}
        </div>
      </Show>
      <Show when={list()}>
        {(all) => (
          <div class={s.rows}>
            <Show when={all().move_app_first}>
              <div class={s.notice} role="status">
                <WarningCircle size={15} />
                <span>{t("browser.section.moveAppFirst")}</span>
              </div>
            </Show>
            <Show
              when={all().browsers.length > 0}
              fallback={
                <div class={s.emptyRow}>
                  <div class={s.glyph}>
                    <BrowserGlyph size={16} muted />
                  </div>
                  <div class={s.noBrowser}>{t("browser.section.noBrowser")}</div>
                </div>
              }
            >
              <For each={all().browsers}>
                {(b) => (
                  <Row
                    browser={b}
                    menuFor={menuFor()}
                    setMenuFor={setMenuFor}
                    disabled={all().move_app_first || (busy()[b.id] ?? false)}
                  />
                )}
              </For>
            </Show>
          </div>
        )}
      </Show>
    </section>
  );
}
