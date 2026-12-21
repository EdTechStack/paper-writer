/**
 * Deep-link stages for 13A/13B: snapshot mode lays out the main window at
 * 1520×930, so the small window's content is centred on the board's presentation
 * gradient instead of being enlarged. The real app opens separate windows
 * (`#about-window`, `#acknowledgements-window`).
 */
import { createEffect, createSignal, on, Show } from "solid-js";
import { useScreenReady } from "~/shell/screens";
import type { AboutInfo, Notice } from "~/ipc/client";
import { AboutPanel } from "./AboutPanel";
import { AcknowledgementsPanel } from "./AcknowledgementsPanel";
import { aboutInfo, notices, openAcknowledgementsWindow } from "./window";
import styles from "./InfoStage.module.css";

type Stage = {
  window: "about" | "acknowledgements";
  /** 13A-notex: pretend the LaTeX component is missing. */
  texMissing?: boolean;
  select?: string;
  query?: string;
};

const [stage, setStage] = createSignal<Stage | null>(null);
const [info, setInfo] = createSignal<AboutInfo | null>(null);
const [list, setList] = createSignal<Notice[] | null>(null);

export function showInfoStage(next: Stage) {
  setStage(next);
}

export function hideInfoStage() {
  setStage(null);
}

export function InfoStage() {
  createEffect(
    on(stage, (s) => {
      if (!s) return;
      if (s.window === "about" && !info()) void aboutInfo().then(setInfo);
      if (s.window === "acknowledgements" && !list()) void notices().then(setList);
    }),
  );
  const ready = () => {
    const s = stage();
    if (!s) return true;
    return s.window === "about" ? info() !== null : list() !== null;
  };
  useScreenReady(ready);

  const about = () => {
    const i = info();
    if (!i) return null;
    return stage()?.texMissing ? { ...i, tex_version: null } : i;
  };

  return (
    <Show when={stage()}>
      {(state) => (
        <div class={state().window === "about" ? styles.stageAbout : styles.stageAck} data-info-stage>
          <Show when={state().window === "about" && about()}>
            {(i) => <AboutPanel info={i()} stage onAcknowledgements={() => void openAcknowledgementsWindow()} />}
          </Show>
          <Show when={state().window === "acknowledgements" && list()}>
            {(items) => <AcknowledgementsPanel notices={items()} stage select={state().select} query={state().query} />}
          </Show>
        </div>
      )}
    </Show>
  );
}
