/**
 * Motion Lab (Issue 5b gate 2): every motion catalogue row (A1–D6) on a mini
 * fixture, with slow-motion ×5 and reduced-motion switches. Dev only
 * (`--screen gallery-motion`, `#/gallery/motion`).
 *
 * `--screen` boots with instant motion so snapshots never catch a spring; the
 * Lab turns it off while mounted (restoring the boot value on cleanup) or
 * nothing would move. It also owns the two dev switches and puts the time scale
 * and reduced-motion override back on unmount.
 */
import { createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { Toggle } from "~/components";
import {
  instantMotion,
  motionTimeScale,
  reducedMotion,
  setInstantMotion,
  setMotionTimeScale,
  setReducedMotionOverride,
} from "~/design/motion";
import { ShellFixtures } from "./motionLab/ShellFixtures";
import { ListFixtures } from "./motionLab/ListFixtures";
import { PaneFixtures } from "./motionLab/PaneFixtures";
import { FeedbackFixtures } from "./motionLab/FeedbackFixtures";
import s from "./MotionLab.module.css";

function Group(props: { code: string; title: string; children: JSX.Element }) {
  return (
    <section class={s.group} aria-labelledby={`motion-group-${props.code}`}>
      <header class={s.groupHead}>
        <span id={`motion-group-${props.code}`} class={s.groupCode}>
          {props.code}
        </span>
        <span class={s.groupTitle}>{props.title}</span>
      </header>
      <div class={s.cards}>{props.children}</div>
    </section>
  );
}

export function MotionLab() {
  const bootedInstant = instantMotion();
  const [slow, setSlow] = createSignal(motionTimeScale() > 1);
  const [reduced, setReduced] = createSignal(reducedMotion());

  onMount(() => setInstantMotion(false));
  onCleanup(() => {
    setInstantMotion(bootedInstant);
    setMotionTimeScale(1);
    setReducedMotionOverride(null);
  });

  return (
    <div class={s.lab}>
      <header class={s.header}>
        <div class={s.headText}>
          <div class={s.title}>Motion Lab</div>
          <div class={s.subtitle}>Issue 5b · trigger every catalogue row, slow-mo ×5 and reduced motion</div>
        </div>
        <div class={s.switches}>
          <div class={s.switchLabel}>
            <Toggle
              size="sm"
              label="Slow motion ×5"
              checked={slow()}
              onChange={(value) => {
                setSlow(value);
                setMotionTimeScale(value ? 5 : 1);
              }}
            />
            <span>Slow motion ×5</span>
          </div>
          <div class={s.switchLabel}>
            <Toggle
              size="sm"
              label="Reduce motion"
              checked={reduced()}
              onChange={(value) => {
                setReduced(value);
                setReducedMotionOverride(value);
              }}
            />
            <span>Reduce motion</span>
          </div>
        </div>
      </header>

      <div class={s.content}>
        <Group code="A" title="Shell">
          <ShellFixtures />
        </Group>
        <Group code="B" title="Lists, tables, grids">
          <ListFixtures />
        </Group>
        <Group code="C" title="Panes and inspectors">
          <PaneFixtures />
        </Group>
        <Group code="D" title="Feedback moments">
          <FeedbackFixtures />
        </Group>
      </div>
    </div>
  );
}
