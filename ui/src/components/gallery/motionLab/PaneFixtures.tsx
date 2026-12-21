/**
 * Motion Lab, group C (panes & inspectors): C1–C9 on mini fixtures (dev only).
 * Direct primitive calls where the real motion lands in wave 2.
 */
import { For, Show, createEffect, createSignal, on, onMount } from "solid-js";
import { SegmentedControl } from "~/components";
import { paintIn, move, setInstant, Swap } from "~/design/motion";
import { cx } from "~/components/lib/overlay";
import { Chip, Line, Row } from "./shared";
import { ZoomFixture } from "./ShellFixtures";
import s from "../MotionLab.module.css";

function C1() {
  const [selected, setSelected] = createSignal("Retrieval Strategies");
  const items = ["Retrieval Strategies", "Evaluation", "Related Work"];
  return (
    <Row
      code="C1"
      title="Inspector content changes"
      note="Content cross-fades (fade.base); no slide — the inspector is the same object, only its content changed."
      wide
      actions={
        <>
          <For each={items}>
            {(item) => (
              <Chip on={selected() === item} onClick={() => setSelected(item)}>
                {item.split(" ")[0]}
              </Chip>
            )}
          </For>
        </>
      }
    >
      <div class={s.split}>
        <div class={s.splitList}>
          <For each={items}>
            {(item) => (
              <button
                type="button"
                class={cx(s.numRow, s.hoverRow)}
                data-selected={selected() === item}
                onClick={() => setSelected(item)}
              >
                <span class={s.rowTitle}>{item}</span>
                <span class={s.rowMeta}>2024</span>
              </button>
            )}
          </For>
        </div>
        <div class={s.splitPane}>
          <Swap key={selected()}>
            {() => (
              <div class={s.paneContent}>
                <span class={s.viewTitle}>{selected()}</span>
                <span class={s.paneMeta}>34 pages · annotated</span>
                <Line w="90%" />
                <Line w="72%" />
                <Line w="80%" />
              </div>
            )}
          </Swap>
        </div>
      </div>
    </Row>
  );
}

function C2() {
  const [open, setOpen] = createSignal(true);
  let wrap!: HTMLDivElement;
  let pane!: HTMLDivElement;
  onMount(() => {
    setInstant(wrap, { width: 178 });
    setInstant(pane, { x: 0, opacity: 1 });
  });
  createEffect(
    on(
      open,
      (value) => {
        move(wrap, { width: value ? 178 : 0 }, "default");
        move(pane, { x: value ? 0 : 16, opacity: value ? 1 : 0 }, "default");
      },
      { defer: true },
    ),
  );
  return (
    <Row
      code="C2"
      title="Inspector shows / hides"
      note="Inspector slides from +16 px with fade; the list width follows on one spring via a CSS var (allowed layout #3)."
      actions={
        <Chip on={open()} onClick={() => setOpen((v) => !v)}>
          {open() ? "Hide inspector" : "Show inspector"}
        </Chip>
      }
    >
      <div class={s.inspectorStage}>
        <div class={s.inspectorList}>
          <For each={["Paper", "Paper", "Paper"]}>
            {(item, i) => (
              <div class={s.numRow} data-selected={i() === 0}>
                <span class={s.rowTitle}>{`${item} ${i() + 1}`}</span>
              </div>
            )}
          </For>
        </div>
        <div ref={wrap} class={s.inspectorWrap}>
          <div ref={pane} class={s.inspectorPane}>
            <span class={s.viewTitle}>Retrieval Strategies</span>
            <Line w="88%" />
            <Line w="64%" />
            <Line w="76%" />
          </div>
        </div>
      </div>
    </Row>
  );
}

const PANES = [
  { value: "preview", label: "Preview" },
  { value: "notes", label: "Notes" },
  { value: "paper", label: "Paper" },
] as const;

function C3() {
  const [pane, setPane] = createSignal<"preview" | "notes" | "paper">("preview");
  const [dir, setDir] = createSignal(1);
  const change = (next: "preview" | "notes" | "paper") => {
    const order = PANES.map((p) => p.value);
    setDir(order.indexOf(next) >= order.indexOf(pane()) ? 1 : -1);
    setPane(next);
  };
  return (
    <Row
      code="C3"
      title="Write right-pane switch"
      note="Old pane fades out; new pane fades in with x ±8 in the toggle's direction. Preview keeps its last page during the fade."
      wide
      actions={
        <SegmentedControl
          label="Right pane"
          variant="toolbar"
          value={pane()}
          onChange={change}
          options={PANES.map((p) => ({ value: p.value, label: p.label }))}
        />
      }
    >
      <div class={s.paneBox}>
        <Swap key={pane()} class={s.swapFill} from={() => ({ x: dir() * 8 })}>
          {() => (
            <div class={s.paneContent}>
              <span class={s.viewTitle}>{PANES.find((p) => p.value === pane())?.label}</span>
              <Show
                when={pane() === "preview"}
                fallback={
                  <div>
                    <Line w="82%" />
                    <Line w="66%" />
                    <Line w="74%" />
                  </div>
                }
              >
                <div class={s.previewPage}>
                  <Line w="92%" />
                  <Line w="78%" />
                  <Line w="84%" />
                </div>
              </Show>
            </div>
          )}
        </Swap>
      </div>
    </Row>
  );
}

function C4() {
  const [focus, setFocus] = createSignal(false);
  let left!: HTMLDivElement;
  let right!: HTMLDivElement;
  let leftInner!: HTMLDivElement;
  let rightInner!: HTMLDivElement;
  createEffect(
    on(
      focus,
      (value) => {
        move(left, { width: value ? 0 : 84 }, "default");
        move(right, { width: value ? 0 : 120 }, "default");
        move(leftInner, { x: value ? 16 : 0, opacity: value ? 0 : 1 }, "default");
        move(rightInner, { x: value ? 16 : 0, opacity: value ? 0 : 1 }, "default");
      },
      { defer: true },
    ),
  );
  return (
    <Row
      code="C4"
      title="Focus mode on / off"
      note="Right pane and sidebar slide out (x ±16 + fade, same spring); the editor column re-centres on the same spring. Off reverses."
      wide
      actions={
        <Chip on={focus()} onClick={() => setFocus((v) => !v)}>
          {focus() ? "Leave focus" : "Enter focus"}
        </Chip>
      }
    >
      <div class={s.focusStage}>
        <div ref={left} class={s.focusSide}>
          <div ref={leftInner} class={s.focusSideInner}>
            <span class={s.navItem}>Chapters</span>
            <span class={s.navItem}>Notes</span>
          </div>
        </div>
        <div class={s.focusEditor}>
          <span class={s.viewTitle}>3 · Retrieval Strategies</span>
          <Line w="92%" />
          <Line w="84%" />
          <Line w="88%" />
          <Line w="60%" />
        </div>
        <div ref={right} class={s.focusSide}>
          <div ref={rightInner} class={s.focusSideInner}>
            <span class={s.navItem}>Preview</span>
            <Line w="80%" />
            <Line w="66%" />
          </div>
        </div>
      </div>
    </Row>
  );
}

function C5() {
  return (
    <ZoomFixture
      code="C5"
      title="Notes: open a note"
      note="Editor content cross-fades; the note list keeps its scroll. The expanded note zooms from its card and back (A3 pattern)."
      items={["Reading queue", "Method notes", "Open questions", "Meeting 12 Nov"]}
    />
  );
}

function C6() {
  const [painted, setPainted] = createSignal(false);
  let highlight!: HTMLSpanElement;
  let note!: HTMLDivElement;
  let pill!: HTMLDivElement;
  onMount(() => {
    setInstant(highlight, { scaleX: 0 });
    setInstant(note, { opacity: 0, scale: 0.85 });
    setInstant(pill, { opacity: 0, scale: 0.9 });
  });
  const paint = () => {
    setPainted(true);
    queueMicrotask(() => {
      setInstant(highlight, { scaleX: 0 });
      paintIn(highlight);
      setInstant(note, { opacity: 0, scale: 0.85 });
      move(note, { opacity: 1, scale: 1 }, "default");
      setInstant(pill, { opacity: 0, scale: 0.9 });
      move(pill, { opacity: 1, scale: 1 }, "default");
    });
  };
  const reset = () => {
    setPainted(false);
    setInstant(highlight, { scaleX: 0 });
    setInstant(note, { opacity: 0, scale: 0.85 });
    setInstant(pill, { opacity: 0, scale: 0.9 });
  };
  return (
    <Row
      code="C6"
      title="Reader highlight, margin note, pill"
      note="Highlight paints left → right (180 ms). Margin note grows from its highlight. Selection pill grows from the selection."
      wide
      actions={
        <>
          <Chip on={painted()} onClick={paint}>
            Paint highlight
          </Chip>
          <Chip onClick={reset}>Reset</Chip>
        </>
      }
    >
      <div class={s.readerStage}>
        <p class={s.readerText}>
          Retrieval quality depends on both the{" "}
          <span ref={highlight} class={s.highlight}>
            sequence representation and the token budget
          </span>
          , because truncation changes what the model can see.
        </p>
        <div ref={pill} class={s.selectionPill}>
          Highlight
        </div>
        <div ref={note} class={s.marginNote}>
          <span class={s.marginNoteTitle}>Note</span>
          Compare §3.1 with the 2024 ablation.
        </div>
      </div>
    </Row>
  );
}

const VERSIONS = ["v24", "v23", "v22", "v21", "v20"];

function C7() {
  const [index, setIndex] = createSignal(0);
  let marker!: HTMLSpanElement;
  onMount(() => setInstant(marker, { left: "8px" }));
  createEffect(on(index, (i) => move(marker, { left: `${8 + i * 44}px` }, "default"), { defer: true }));
  return (
    <Row
      code="C7"
      title="History: pick another version"
      note="Timeline marker slides (default); the compare stage cross-fades (fade.base)."
      actions={
        <>
          <Chip onClick={() => setIndex((i) => Math.max(0, i - 1))} disabled={index() === 0}>
            ← Older
          </Chip>
          <Chip onClick={() => setIndex((i) => Math.min(4, i + 1))} disabled={index() === 4}>
            Newer →
          </Chip>
        </>
      }
    >
      <div class={s.timeline}>
        <span class={s.timelineTrack} />
        <For each={VERSIONS}>
          {(v, i) => (
            <button
              type="button"
              class={cx(s.timelineDot, index() === i() && s.timelineDotOn)}
              style={{ left: `${6 + i() * 44}px` }}
              onClick={() => setIndex(i())}
              aria-label={v}
            />
          )}
        </For>
        <span ref={marker} class={s.timelineMarker} />
      </div>
      <div class={s.compareStage}>
        <Swap key={index()}>
          {() => (
            <div class={s.paneContent}>
              <span class={s.viewTitle}>{VERSIONS[index()]} · saved</span>
              <Line w="86%" />
              <Line w="62%" />
            </div>
          )}
        </Swap>
      </div>
    </Row>
  );
}

function C8() {
  const [open, setOpen] = createSignal(false);
  let marker!: HTMLSpanElement;
  let card: HTMLDivElement | undefined;
  const toggle = () => {
    if (open()) {
      if (card) {
        const el = card;
        move(el, { opacity: 0, scale: 0.96 }, "snappy").finished.then(() => setOpen(false), () => setOpen(false));
      } else setOpen(false);
      return;
    }
    setOpen(true);
    queueMicrotask(() => {
      if (!card) return;
      const r = card.getBoundingClientRect();
      const m = marker.getBoundingClientRect();
      card.style.transformOrigin = `${m.left - r.left + m.width / 2}px ${m.top - r.top + m.height / 2}px`;
      move(card, { opacity: [0, 1], scale: [0.96, 1] }, "snappy");
    });
  };
  return (
    <Row
      code="C8"
      title="Diagnostic card"
      note="Grows from its line marker (snappy), leaves the same way."
      wide
      actions={
        <Chip on={open()} onClick={toggle}>
          {open() ? "Dismiss card" : "Show diagnostic"}
        </Chip>
      }
    >
      <div class={s.diagStage}>
        <div class={s.diagLine}>
          <span ref={marker} class={s.diagMarker} />
          <span class={s.diagText}>The citation key is unknown.</span>
        </div>
        <Show when={open()}>
          <div ref={card} class={s.diagCard}>
            <span class={s.viewTitle}>Unknown citation</span>
            <span class={s.note}>Add @smith2024 to the bibliography, or fix the key.</span>
            <Chip onClick={() => setOpen(false)}>Quick fix</Chip>
          </div>
        </Show>
      </div>
    </Row>
  );
}

function C9() {
  const [mode, setMode] = createSignal<"form" | "code">("form");
  return (
    <Row
      code="C9"
      title="Document Settings Form ⇄ Typst"
      note="Cross-fade (fade.base); the field under the caret stays in place."
      actions={
        <SegmentedControl
          label="Settings editor"
          variant="compact"
          value={mode()}
          onChange={setMode}
          options={[
            { value: "form", label: "Form" },
            { value: "code", label: "Typst" },
          ]}
        />
      }
    >
      <div class={s.formStage}>
        <Swap key={mode()} class={s.swapFill}>
          {() => (
            <div class={s.formBox}>
              <Show
                when={mode() === "code"}
                fallback={
                  <div class={s.formFields}>
                    <span class={s.fieldLabel}>Paper size</span>
                    <span class={s.fieldValue}>A4</span>
                    <span class={s.fieldLabel}>Margins</span>
                    <span class={s.fieldValue}>2.5 cm</span>
                    <span class={s.fieldLabel}>Font</span>
                    <span class={s.fieldValue}>New Computer Modern</span>
                  </div>
                }
              >
                <pre class={s.codeBlock}>{`#set page(paper: "a4", margin: 2.5cm)\n#set text(font: "New Computer Modern")`}</pre>
              </Show>
            </div>
          )}
        </Swap>
      </div>
    </Row>
  );
}

export function PaneFixtures() {
  return (
    <>
      <C1 />
      <C2 />
      <C3 />
      <C4 />
      <C5 />
      <C6 />
      <C7 />
      <C8 />
      <C9 />
    </>
  );
}
