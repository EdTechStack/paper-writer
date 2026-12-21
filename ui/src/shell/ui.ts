/** Window chrome state (sidebar / inspector visibility). */
import { createSignal } from "solid-js";

const [sidebarCollapsed, setSidebarCollapsed] = createSignal(false);
const [inspectorHidden, setInspectorHidden] = createSignal(false);

export { inspectorHidden, setInspectorHidden, setSidebarCollapsed, sidebarCollapsed };

export function toggleSidebar() {
  setSidebarCollapsed((c) => !c);
}

export function toggleInspector() {
  setInspectorHidden((h) => !h);
}
