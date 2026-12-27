/**
 * Keyboard shortcuts (Issue 13): registers the Settings pane and its deep
 * links. Imported once for its side effects (see `~/shell/startup`).
 */
import { registerSettingsPane } from "~/features/settings";
import { ShortcutsPage } from "./ShortcutsPage";
import "./screens";

registerSettingsPane("shortcuts", ShortcutsPage);

export { ShortcutsPage } from "./ShortcutsPage";
export { ShortcutsPage as Page } from "./ShortcutsPage";
