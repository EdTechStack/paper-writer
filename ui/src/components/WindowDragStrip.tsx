/** Off the Mac a modal scrim covers the title bar; this strip keeps the window movable. */
import { Show } from "solid-js";
import { isMac } from "~/lib/platform";

export function WindowDragStrip() {
  return (
    <Show when={!isMac}>
      <div style={{ position: "absolute", inset: "0 0 auto 0", height: "var(--toolbar-h)" }} data-tauri-drag-region />
    </Show>
  );
}
