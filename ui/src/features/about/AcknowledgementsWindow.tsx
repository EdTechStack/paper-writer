/**
 * Stand-alone Acknowledgements window (`#acknowledgements-window`): 780×560,
 * opened from About or Help. Esc/⌘W close; search and list are in the panel.
 */
import { createSignal, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import type { Notice } from "~/ipc/client";
import { ToastHost } from "~/components/Toast";
import { AcknowledgementsPanel } from "./AcknowledgementsPanel";
import { notices } from "./window";
import s from "./InfoWindow.module.css";

export function AcknowledgementsWindow() {
  const [list, setList] = createSignal<Notice[] | null>(null);
  onMount(() => {
    void notices().then(setList).catch((e) => console.error("[acknowledgements]", e));
  });
  return (
    <>
      <main class={s.window}>
        <Show when={list()}>{(items) => <AcknowledgementsPanel notices={items()} />}</Show>
      </main>
      {/* No shell here: "Copy License" needs its own toast host. */}
      <ToastHost />
    </>
  );
}

/** Boot the Acknowledgements webview (`#acknowledgements-window`). */
export function mountAcknowledgementsWindow(root: HTMLElement) {
  return render(() => <AcknowledgementsWindow />, root);
}
