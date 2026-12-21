/**
 * Motion Lab, group D (feedback moments): D1–D6 (dev only). Real `Button`,
 * `IconButton`, `ProgressBar`, `ProgressDots` where they exist.
 */
import { For, Show, createEffect, createSignal, on, onCleanup, type JSX } from "solid-js";
import { Button, IconButton, ProgressBar, ProgressDots, StatusIcon } from "~/components";
import { Check, Copy, Pin, Plus, Search } from "~/design/icons";
import { drawCheck, fadeTo, move, setInstant } from "~/design/motion";
import { cx } from "~/components/lib/overlay";
import { Chip, PressCard, Row } from "./shared";
import s from "../MotionLab.module.css";

function D1() {
  return (
    <Row
      code="D1"
      title="Every button / card / row"
      note="Press: scale 0.97 on pointer-down everywhere (cards 0.98). Sidebar rows and menu rows highlight only, no scale."
      wide
    >
      <div class={s.pressGrid}>
        <Button variant="primary">Create project</Button>
        <Button variant="secondary">Secondary</Button>
        <IconButton variant="control" label="Search" icon={<Search size={14} />} />
        <IconButton variant="control" label="Add" icon={<Plus size={14} />} />
        <PressCard class={s.pressTile}>Project card</PressCard>
        <button type="button" class={s.pressSidebarRow}>
          Library
        </button>
      </div>
    </Row>
  );
}

function ToggleGlyph(props: { label: string; off: JSX.Element; on: JSX.Element; onLabel: string }) {
  const [pressed, setPressed] = createSignal(false);
  let glyph!: HTMLSpanElement;
  const click = () => {
    setPressed((v) => !v);
    queueMicrotask(() => {
      setInstant(glyph, { scale: 0.85 });
      move(glyph, { scale: 1 }, "snappy");
    });
  };
  return (
    <Chip on={pressed()} onClick={click} label={props.label}>
      <span ref={glyph} class={s.glyph}>
        {pressed() ? props.on : props.off}
      </span>
      <span>{pressed() ? props.onLabel : props.label}</span>
    </Chip>
  );
}

function D2() {
  return (
    <Row
      code="D2"
      title="Toggle icons (Pin, star, copy)"
      note="Glyph swap scales 0.85→1 (snappy) once, on the causal click only."
      actions={
        <>
          <ToggleGlyph label="Pin" onLabel="Pinned" off={<Pin size={13} />} on={<Pin size={13} filled />} />
          <ToggleGlyph label="Copy" onLabel="Copied" off={<Copy size={13} />} on={<Check size={13} />} />
        </>
      }
    >
      <span class={s.note}>The glyph swaps, then settles. No looping animation.</span>
    </Row>
  );
}

function D3() {
  const [drawn, setDrawn] = createSignal(false);
  return (
    <Row
      code="D3"
      title="Export done / version saved"
      note="The check mark draws (stroke 260 ms, fade.base curve) in the toast or sheet. Sidebar History meta cross-fades."
      actions={
        <>
          <Chip onClick={() => setDrawn(true)}>Draw check</Chip>
          <Chip onClick={() => setDrawn(false)}>Reset</Chip>
        </>
      }
    >
      <div class={s.checkStage}>
        <Show when={drawn()} fallback={<span class={s.emptyHint}>No check yet.</span>}>
          <svg class={s.checkSvg} width="52" height="52" viewBox="0 0 52 52" aria-label="Done">
            <circle cx="26" cy="26" r="24" fill="var(--c-success-soft)" />
            <path
              ref={(el) => queueMicrotask(() => drawCheck(el))}
              d="M15 27l7.5 7.5L37 19"
              fill="none"
              stroke="var(--c-success)"
              stroke-width="3.5"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </Show>
      </div>
    </Row>
  );
}

const STATUS = [
  { label: "Waiting", cls: s.dotWaiting, token: "--c-dot-off" },
  { label: "Active", cls: s.dotActive, token: "--c-accent" },
  { label: "Done", cls: s.dotDone, token: "--c-success" },
  { label: "Failed", cls: s.dotFailed, token: "--c-danger" },
] as const;

function D4() {
  const [index, setIndex] = createSignal(0);
  let dot!: HTMLSpanElement;
  const next = () => {
    const nextIndex = (index() + 1) % STATUS.length;
    setIndex(nextIndex);
    const token = STATUS[nextIndex]!.token;
    const value = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
    fadeTo(dot, { backgroundColor: value || "currentColor" }, "fast");
  };
  return (
    <Row
      code="D4"
      title="Backup / sync status"
      note="Status dot colour cross-fades. Spinner only while a real request runs. No idle pulsing."
      actions={<Chip onClick={next}>Next state</Chip>}
    >
      <div class={s.statusRow}>
        <span ref={dot} class={cx(s.statusDot, STATUS[index()]!.cls)} />
        <span>{STATUS[index()]!.label}</span>
        <span class={s.statusSpinner}>
          <Show when={index() === 1}>
            <StatusIcon state="active" />
          </Show>
        </span>
      </div>
    </Row>
  );
}

function D5() {
  const [value, setValue] = createSignal(0.2);
  let stage!: HTMLDivElement;
  createEffect(
    on(value, (v) => {
      if (v < 1) return;
      const timer = setTimeout(() => {
        fadeTo(stage, { opacity: 0 }, "base").finished.then(() => {
          setValue(0.2);
          fadeTo(stage, { opacity: [0, 1] }, "base");
        });
      }, 400);
      onCleanup(() => clearTimeout(timer));
    }),
  );
  return (
    <Row
      code="D5"
      title="Progress bars"
      note="Determinate value follows with snappy (never jumps back); done fades out after 400 ms."
      actions={
        <>
          <Chip onClick={() => setValue((v) => Math.min(1, Math.round((v + 0.2) * 10) / 10))}>Advance</Chip>
          <Chip onClick={() => setValue(0.2)}>Reset</Chip>
        </>
      }
    >
      <div ref={stage} class={s.progressStage}>
        <ProgressBar value={value()} label="Export progress" />
        <span class={s.progressMeta}>{Math.round(value() * 100)}%</span>
      </div>
    </Row>
  );
}

function D6() {
  const [step, setStep] = createSignal(0);
  return (
    <Row
      code="D6"
      title="Onboarding step dots"
      note="Dots keep their step slides; the active dot morphs 6→18 (default)."
      actions={
        <>
          <Chip onClick={() => setStep((s) => Math.max(0, s - 1))} disabled={step() === 0}>
            ← Back
          </Chip>
          <Chip onClick={() => setStep((s) => Math.min(5, s + 1))} disabled={step() === 5}>
            Next →
          </Chip>
        </>
      }
    >
      <div class={s.dotsRow}>
        <ProgressDots count={6} index={step()} label="Onboarding step" />
        <span class={s.note}>Step {step() + 1} of 6</span>
      </div>
    </Row>
  );
}

export function FeedbackFixtures() {
  return (
    <>
      <For each={[D1, D2, D3, D4, D5, D6]}>{(Fixture) => <Fixture />}</For>
    </>
  );
}
