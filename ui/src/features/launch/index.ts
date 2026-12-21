/**
 * 00A launch screen (Issue 1 §7.1). Mounted outside the shell (its overlay host
 * only exists after boot) by `main.tsx`; shown only when startup work (bootstrap
 * + project list) takes longer than 400 ms and the user hasn't turned it off.
 */
import { createEffect, createRoot } from "solid-js";
import { render } from "solid-js/web";
import { registerScreen } from "~/shell/screens";
import { bootstrap, projects } from "~/shell/stores";
import { createLaunchGate } from "./launchGate";
import { hideLaunch, LaunchOverlay, showLaunch } from "./LaunchOverlay";
import { QUOTES } from "./quotes";

let mounted = false;
// The 00A deep link pins the screen; normal startup hides it when work is done.
let pinned = false;

export function mountLaunch() {
  if (mounted || typeof document === "undefined") return;
  mounted = true;
  const host = document.createElement("div");
  host.id = "tw-launch";
  document.body.appendChild(host);
  render(LaunchOverlay, host);

  createRoot(() => {
    const gate = createLaunchGate({
      enabled: () => !pinned && (bootstrap()?.settings.general?.show_launch_quote ?? true),
      onShow: () => showLaunch(),
      onHide: () => !pinned && hideLaunch(),
    });
    // Measured from app start (main.tsx), not navigation start: dev-server script loading doesn't count.
    gate.start();
    createEffect(() => {
      const b = bootstrap();
      if (b && b.settings.general?.show_launch_quote === false) gate.cancel();
      if (b && projects.loaded) gate.done();
    });
  });
}

registerScreen("00A", {
  description: "Launch screen (static frame)",
  route: { kind: "home", filter: "all" },
  setup: () => {
    pinned = true;
    showLaunch({ still: true, quote: QUOTES[0] });
  },
});
