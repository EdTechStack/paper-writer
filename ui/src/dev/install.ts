/**
 * Dev tooling boot (one side-effect import in `main.tsx`):
 * performance scripts (`--perf-script`), the Perf HUD (⌃⌥⌘P) and the idle
 * preload of the next route chunk. All of it is inert in release builds and in
 * a plain browser tab.
 */

import { installPerfHud } from "./PerfHud";
import { preloadNextChunks } from "./idlePreload";
import { registerPerfScreens } from "./perfScripts";

registerPerfScreens();
installPerfHud();
preloadNextChunks();
