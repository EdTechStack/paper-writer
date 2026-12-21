/** Small-screen nav: logo + Menu button opening a full-width panel (links + OS switcher). */
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { requestHighlight, requestTileSheet, scrollToSection } from "~/lib/page-events";
import { FEATURE_ITEMS, HIGHLIGHT_ITEMS } from "./menu-state";
import OSSwitcher from "./OSSwitcher";
import styles from "./MobileNav.module.css";

interface Props {
  base: string;
  roadmapHref: string;
  docsHref: string;
  technicalHref: string;
  highlightsHref: string;
  githubHref: string;
  roadmapCurrent: boolean;
  docsCurrent: boolean;
  landing: boolean;
}

export default function MobileNav(props: Props) {
  const [open, setOpen] = createSignal(false);
  let button: HTMLButtonElement | undefined;
  let panel: HTMLDivElement | undefined;

  function close(returnFocus = false) {
    setOpen(false);
    if (returnFocus) button?.focus();
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && open()) {
      event.preventDefault();
      close(true);
    }
  }

  onMount(() => {
    document.addEventListener("keydown", onKeyDown);
    onCleanup(() => document.removeEventListener("keydown", onKeyDown));
  });

  return (
    <div class={styles.root} onKeyDown={onKeyDown}>
      <button
        type="button"
        ref={button}
        class={styles.button}
        aria-label={open() ? "Close menu" : "Open menu"}
        aria-expanded={open()}
        aria-controls="mobile-nav-panel"
        onClick={() => setOpen((v) => !v)}
      >
        <span>{open() ? "Close" : "Menu"}</span>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          {open() ? (
            <path d="M3 3l10 10M13 3L3 13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
          ) : (
            <path d="M2 4.5h12M2 8h12M2 11.5h12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
          )}
        </svg>
      </button>
      <Show when={open()}>
        <div ref={panel} id="mobile-nav-panel" class={styles.panel} aria-label="Site menu">
          <a class={styles.link} href={props.highlightsHref} onClick={() => close()}>Highlights</a>
          <ul class={styles.featureList} aria-label="Highlights">
            <For each={HIGHLIGHT_ITEMS}>
              {(item) => (
                <li>
                  <a
                    class={styles.subLink}
                    data-highlight={item.card}
                    href={`${props.base}#highlights-${item.card}`}
                    onClick={(event) => {
                      if (props.landing) {
                        event.preventDefault();
                        scrollToSection("highlights");
                        requestHighlight(item.card);
                      }
                      close();
                    }}
                  >
                    {item.label}
                  </a>
                </li>
              )}
            </For>
          </ul>
          <a class={styles.link} href={`${props.base}#features`} onClick={() => close()}>Features</a>
          <ul class={styles.featureList} aria-label="Features">
            <For each={FEATURE_ITEMS}>
              {(item) => (
                <li>
                  <a
                    class={styles.subLink}
                    data-feature={item.id}
                    href={props.landing ? `${props.base}#features` : `${props.base}?sheet=${item.sheet}`}
                    onClick={(event) => {
                      if (props.landing) {
                        event.preventDefault();
                        scrollToSection("features");
                        requestTileSheet(item.sheet);
                      }
                      close();
                    }}
                  >
                    {item.label}
                  </a>
                </li>
              )}
            </For>
          </ul>
          <a class={styles.link} href={props.technicalHref} onClick={() => close()}>Technical</a>
          <a
            class={styles.link}
            aria-current={props.roadmapCurrent ? "page" : undefined}
            data-active={props.roadmapCurrent ? "true" : undefined}
            href={props.roadmapHref}
            onClick={() => close()}
          >
            Roadmap
          </a>
          <a
            class={styles.link}
            aria-current={props.docsCurrent ? "page" : undefined}
            data-active={props.docsCurrent ? "true" : undefined}
            href={props.docsHref}
            onClick={() => close()}
          >
            Docs
          </a>
          <a class={styles.link} href={props.githubHref} onClick={() => close()}>GitHub</a>
          <div class={styles.osRow}>
            <span class={styles.osLabel}>System</span>
            <OSSwitcher />
          </div>
        </div>
      </Show>
    </div>
  );
}
