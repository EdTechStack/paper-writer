/** 21F onboarding card "Save papers from your browser" (connected / not connected). */
import { For, onMount, Show } from "solid-js";
import { t } from "~/i18n";
import { CheckSmall } from "./icons";
import { connectBrowser, connections, loadConnections, rowError } from "./store";
import s from "./BrowserCard.module.css";

export function BrowserCard() {
  onMount(() => void loadConnections());
  const list = () => connections()?.browsers ?? [];
  const connected = () => list().filter((b) => b.state === "connected");
  const error = () => list().map((b) => rowError(b.id)).find(Boolean) ?? null;

  return (
    <Show when={list().length > 0}>
      <div class={s.card}>
        <Show
          when={connected().length > 0}
          fallback={
            <>
              <span class={s.emptyMark} aria-hidden="true" />
              <div class={s.content}>
                <div class={s.title}>{t("browser.section.title")}</div>
                <div class={s.desc}>{t("browser.card.subtitle")}</div>
                <div class={s.links}>
                  <For each={list()}>
                    {(b) => (
                      <button
                        type="button"
                        class={s.link}
                        onClick={(e) => void connectBrowser(b.id, e.currentTarget as HTMLElement)}
                      >
                        {t("browser.card.connect", { name: b.name })}
                      </button>
                    )}
                  </For>
                </div>
                <Show when={error()}>
                  <div class={s.error} role="alert">
                    {error()}
                  </div>
                </Show>
              </div>
            </>
          }
        >
          <span class={s.doneMark} aria-hidden="true">
            <CheckSmall size={12} />
          </span>
          <div class={s.content}>
            <div class={s.titleRow}>
              <span class={s.title}>{t("browser.section.title")}</span>
              <span class={s.badge}>{t("browser.card.connected")}</span>
            </div>
            <div class={s.desc}>{t("browser.card.subtitle")}</div>
            <div class={s.meta}>
              <span class={s.metaCheck}>
                <CheckSmall size={12} />
              </span>
              <span>{t("browser.card.connectedLine", { name: connected()[0]!.name })}</span>
            </div>
          </div>
        </Show>
      </div>
    </Show>
  );
}
