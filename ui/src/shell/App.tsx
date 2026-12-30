import { createSignal, lazy, onCleanup, onMount, Show, Suspense, type Component } from "solid-js";
import { ToastHost } from "~/components/Toast";
import { call, commands } from "~/ipc/client";
import { installKeyboard } from "./actions";
import { installShortcutEvents } from "./shortcuts";
import { listenBackupNotices } from "./backupNotices";
import { installDefaultActions } from "./defaults";
import { registerShellScreens } from "./devScreens";
import { OverlayHost } from "./overlays";
import { router } from "./router";
import { setInstantMotion } from "~/design/motion";
import { activeGallery, reportScreenReady, runScreen, setActiveGallery } from "./screens";
import { loadIssue4 } from "~/features/issue4";
import { listenStoreEvents, loadBootstrap, refetchProjects } from "./stores";
import { featuresReady } from "./startup";
import { LiveRegion } from "./LiveRegion";
import { Window } from "./Window";
import { initCaptionChrome, revealCaptionWindow } from "./captionLayout";
import { initZoom } from "./zoom";

// The component gallery only exists in dev builds (tree-shaken from production).
const Gallery: Component<{ page: string }> | null = import.meta.env.DEV ? lazy(() => import("~/components/gallery/Gallery")) : null;

registerShellScreens();
installDefaultActions();

/** Startup trace marks (ms since navigation start): module → mount → bootstrap → paint. */
const marks = { module: Math.round(performance.now()), mount: 0, bootstrap_done: 0, ready: 0 };
const marksJson = () => JSON.stringify({ ...marks, now: Math.round(performance.now()) });

/** Root: window chrome, router outlet, overlay hosts, boot sequence. */
export const App: Component = () => {
  const [booted, setBooted] = createSignal(false);

  const readHash = () => {
    if (!import.meta.env.DEV) return;
    const m = location.hash.match(/^#\/gallery(?:\/(\w+))?/);
    if (m) setActiveGallery(m[1] ?? "basics");
  };

  onMount(() => {
    marks.mount = Math.round(performance.now());
    // Show the native window once the first frame is committed (no white flash).
    // rAF does not fire while the window is still hidden, so use a macrotask.
    setTimeout(() => {
      marks.ready = Math.round(performance.now());
      // First paint is committed; wait for the window chrome state so the
      // Linux window shows its painted surface at the right corner shape.
      void initCaptionChrome()
        .then(() => call(commands.appReady(marksJson())))
        .then(() => revealCaptionWindow())
        .then(() => void boot());
    }, 0);
    onCleanup(installKeyboard());
    installShortcutEvents();
    // Restore the saved UI zoom before the first content paint (⌘+ / ⌘−).
    initZoom();
    listenStoreEvents();
    listenBackupNotices();
    readHash();
    window.addEventListener("hashchange", readHash);
    onCleanup(() => window.removeEventListener("hashchange", readHash));
  });

  async function boot() {
    // Views/overlays/screens register after the first paint (perf): the route
    // below must not resolve before they exist.
    const [b] = await Promise.all([featuresReady().then(() => loadBootstrap()), loadIssue4()]);
    marks.bootstrap_done = Math.round(performance.now());
    if (b?.screen) {
      setInstantMotion(true);
      // Deep links are deterministic: always 100 %, even after a zoomed session.
      initZoom(true);
      // Typing probes are dev tools: load them only for their deep links.
      if (b.screen.startsWith("typing-perf")) {
        await import("../dev/typingProbe").then((m) => m.registerTypingProbeScreens());
      }
      // A broken deep link must still produce a snapshot (and log why).
      await runScreen(b.screen).catch((e) => console.error(`[screens] ${b.screen} failed`, e));
    } else if (b) {
      const onboardingDone = b.settings.onboarding?.done ?? false;
      if (!onboardingDone) router.reset({ kind: "onboarding", step: b.settings.onboarding?.step ?? "welcome" });
      else if ((b.settings.general?.open_last_project_on_launch ?? true) && b.recent_project)
        router.reset({ kind: "project", projectId: b.recent_project.id, view: "manuscript" });
    }
    await refetchProjects();
    // A gallery deep link: make sure the lazy chunk is loaded before reporting ready.
    if (import.meta.env.DEV && activeGallery()) await import("~/components/gallery/Gallery");
    setBooted(true);
    void call(commands.appInteractive(marksJson()));
    void reportScreenReady();
  }

  return (
    <Show
      when={Gallery && activeGallery()}
      fallback={
        <>
          <Window />
          <Show when={booted()}>
            <OverlayHost />
          </Show>
          <LiveRegion />
          <ToastHost />
        </>
      }
    >
      <Suspense>{Gallery && <Gallery page={activeGallery()!} />}</Suspense>
      <ToastHost />
    </Show>
  );
};
