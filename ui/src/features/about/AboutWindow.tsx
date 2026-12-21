/**
 * Stand-alone About window (`#about-window`): loads `app_about` and renders the
 * 13A card. Esc and ⌘W close (⌘W is the native close item).
 */
import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import type { AboutInfo } from "~/ipc/client";
import { AboutPanel } from "./AboutPanel";
import { closeInfoWindow, openAcknowledgementsWindow } from "./window";
import s from "./InfoWindow.module.css";

export function AboutWindow() {
  const [info, setInfo] = createSignal<AboutInfo | null>(null);
  onMount(() => {
    void import("./window").then((m) => m.aboutInfo().then(setInfo).catch((e) => console.error("[about]", e)));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        closeInfoWindow();
      }
    };
    document.addEventListener("keydown", onKey);
    onCleanup(() => document.removeEventListener("keydown", onKey));
  });
  return (
    <main class={s.window}>
      <Show when={info()}>{(i) => <AboutPanel info={i()} onAcknowledgements={() => void openAcknowledgementsWindow()} />}</Show>
    </main>
  );
}

/** Boot the About webview (`#about-window`). */
export function mountAboutWindow(root: HTMLElement) {
  return render(() => <AboutWindow />, root);
}
