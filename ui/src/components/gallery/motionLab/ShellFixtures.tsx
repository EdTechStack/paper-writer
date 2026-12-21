/**
 * Motion Lab, group A (Shell): A1–A13 on mini fixtures (dev only). Rows whose
 * real motion lands in wave 2 call the primitive directly on the fixture, as
 * the brief asks; components that already move (`Popover`, `Tooltip`, `toast`)
 * are the real ones.
 */
import { For, Show, createEffect, createMemo, createSignal, on, onMount, type JSX } from "solid-js";
import {
  Popover,
  Tooltip,
  Button,
  IconButton,
  toast,
} from "~/components";
import { Check, Books, Notes, Search, Plus, Focus, Pin } from "~/design/icons";
import {
  Swap,
  enterSheet,
  exitSheet,
  fadeTo,
  flip,
  move,
  setInstant,
  zoomFrom,
  zoomTo,
} from "~/design/motion";
import { createPresence } from "~/components/lib/presence";
import { cx } from "~/components/lib/overlay";
import { Line, MiniWindow, PresenceBox, Row, Chip } from "./shared";
import s from "../MotionLab.module.css";

function NavItem(props: { icon: JSX.Element; label: string; on?: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      class={cx(s.navItem, props.on && s.navItemOn)}
      aria-pressed={props.on}
      onClick={() => props.onClick()}
    >
      <span class={s.navIcon}>{props.icon}</span>
      {props.label}
    </button>
  );
}

function A1() {
  const [area, setArea] = createSignal<"library" | "notes">("library");
  return (
    <Row
      code="A1"
      title="Switch area from the sidebar"
      note="Old view fades on top. New view rises 4 px. Toolbar title cross-fades. Sidebar pill slides (keep)."
      wide
      actions={
        <>
          <Chip on={area() === "library"} onClick={() => setArea("library")}>
            Library
          </Chip>
          <Chip on={area() === "notes"} onClick={() => setArea("notes")}>
            Notes
          </Chip>
        </>
      }
    >
      <MiniWindow
        title={
          <Swap key={area()}>
            {() => <span>{area() === "library" ? "Library" : "Notes"}</span>}
          </Swap>
        }
        side={
          <>
            <NavItem icon={<Books size={12} />} label="Library" on={area() === "library"} onClick={() => setArea("library")} />
            <NavItem icon={<Notes size={12} />} label="Notes" on={area() === "notes"} onClick={() => setArea("notes")} />
          </>
        }
      >
        <Swap key={area()} class={s.swapFill} from={{ y: 4 }}>
          {() =>
            area() === "library" ? (
              <div class={s.viewContent}>
                <span class={s.viewTitle}>128 papers</span>
                <Line w="82%" />
                <Line w="64%" />
                <Line w="74%" />
              </div>
            ) : (
              <div class={s.viewContent}>
                <span class={s.viewTitle}>46 notes</span>
                <Line w="70%" />
                <Line w="88%" />
                <Line w="54%" />
              </div>
            )
          }
        </Swap>
      </MiniWindow>
    </Row>
  );
}

function A2() {
  const [index, setIndex] = createSignal(1);
  const [dir, setDir] = createSignal<1 | -1>(1);
  const go = (step: 1 | -1) => {
    const next = Math.max(0, Math.min(2, index() + step));
    if (next === index()) return;
    setDir(step);
    setIndex(next);
  };
  return (
    <Row
      code="A2"
      title="Back / Forward"
      note="Same as A1, but the new view enters from −12 px (Back) or +12 px (Forward)."
      actions={
        <>
          <Chip onClick={() => go(-1)} disabled={index() === 0}>
            ← Back
          </Chip>
          <Chip onClick={() => go(1)} disabled={index() === 2}>
            Forward →
          </Chip>
        </>
      }
    >
      <div class={s.swapStage}>
        <Swap key={index()} from={() => ({ x: dir() * 12 })} class={s.swapFill}>
          {() => (
            <div class={s.viewContent}>
              <span class={s.viewTitle}>{["Paper list", "Paper detail", "Reader"][index()]}</span>
              <Line w="76%" />
              <Line w="58%" />
            </div>
          )}
        </Swap>
      </div>
    </Row>
  );
}

/** A3 / C5: zoom out of a clicked row or card, and back into it. */
function ZoomFixture(props: { code: string; title: string; note: string; items: readonly string[] }) {
  const [open, setOpen] = createSignal<string | null>(null);
  const rows = new Map<string, HTMLElement>();
  let panel: HTMLDivElement | undefined;
  let source: DOMRect | undefined;

  createEffect(
    on(open, (id) => {
      if (!id || !source || !panel) return;
      const rect = source;
      queueMicrotask(() => panel && zoomFrom(panel, rect));
    }),
  );

  const openItem = (id: string, el: HTMLElement) => {
    source = el.getBoundingClientRect();
    setOpen(id);
  };

  const back = () => {
    const id = open();
    if (!id) return;
    const row = rows.get(id);
    const rect = row?.isConnected ? row.getBoundingClientRect() : source;
    if (!panel || !rect) return;
    const el = panel;
    zoomTo(el, rect).finished.then(() => setOpen(null), () => setOpen(null));
  };

  return (
    <Row
      code={props.code}
      title={props.title}
      note={props.note}
      actions={
        <>
          <Chip onClick={back} disabled={!open()}>
            ← Back
          </Chip>
          <Chip onClick={() => setOpen(null)} disabled={!open()}>
            Reset
          </Chip>
        </>
      }
    >
      <div class={s.zoomStage}>
        <Show
          when={open()}
          fallback={
            <div class={s.zoomList}>
              <For each={props.items}>
                {(item) => (
                  <button
                    ref={(el) => rows.set(item, el)}
                    type="button"
                    class={s.zoomRow}
                    onClick={(e) => openItem(item, e.currentTarget)}
                  >
                    <span class={s.zoomThumb} />
                    {item}
                  </button>
                )}
              </For>
            </div>
          }
        >
          <div ref={panel} class={s.zoomPanel}>
            <span class={s.viewTitle}>{open()}</span>
            <Line w="88%" />
            <Line w="70%" />
            <Line w="80%" />
          </div>
        </Show>
      </div>
    </Row>
  );
}

function A3() {
  return (
    <ZoomFixture
      code="A3"
      title="Drill in: open a paper"
      note="New view grows from the clicked row (scale 0.96, origin at the row). Back reverses into the same row."
      items={["Retrieval Strategies", "Evaluation", "Related Work"]}
    />
  );
}

function A4() {
  const [filtered, setFiltered] = createSignal(false);
  return (
    <Row
      code="A4"
      title="Toolbar title changes in place"
      note="Title and subtitle cross-fade (fade.fast). The title column width does not animate."
      actions={
        <Chip on={filtered()} onClick={() => setFiltered((v) => !v)}>
          {filtered() ? "Clear filter" : "Filter unread"}
        </Chip>
      }
    >
      <div class={s.toolbarDemo}>
        <div class={s.toolbarTitle}>
          <Swap key={filtered()}>{() => <span>{filtered() ? "Unread papers" : "All papers"}</span>}</Swap>
        </div>
        <div class={s.toolbarMeta}>
          <Swap key={filtered()}>{() => <span>{filtered() ? "34 of 128" : "128 of 128"}</span>}</Swap>
        </div>
      </div>
    </Row>
  );
}

function A5() {
  const [select, setSelect] = createSignal(false);
  return (
    <Row
      code="A5"
      title="Toolbar actions appear / disappear"
      note="Fade + scale 0.97→1 from their own position (snappy). Neighbours do not slide."
      actions={
        <Chip on={select()} onClick={() => setSelect((v) => !v)}>
          {select() ? "Leave Select mode" : "Enter Select mode"}
        </Chip>
      }
    >
      <div class={s.toolbarDemo}>
        <span class={s.toolbarTitle}>{select() ? "128 papers selected" : "All papers"}</span>
        <span class={s.toolbarActions}>
          <PresenceBox open={select()} class={s.toolbarAction}>
            <IconButton variant="small" label="Select all" icon={<Check size={14} />} />
          </PresenceBox>
          <PresenceBox open={select()} class={s.toolbarAction}>
            <IconButton variant="small" label="Add to collection" icon={<Plus size={14} />} />
          </PresenceBox>
          <IconButton variant="small" label="Search" icon={<Search size={14} />} />
        </span>
      </div>
    </Row>
  );
}

function SlideGroup(props: { items: readonly string[]; value: string; onChange: (value: string) => void }) {
  let thumb!: HTMLSpanElement;
  const buttons = new Map<string, HTMLButtonElement>();
  const place = (animated: boolean) => {
    const button = buttons.get(props.value);
    if (!button) return;
    const to = { left: `${button.offsetLeft}px`, width: `${button.offsetWidth}px` };
    if (animated) move(thumb, to, "default");
    else setInstant(thumb, to);
  };
  onMount(() => place(false));
  createEffect(on(() => props.value, () => place(true), { defer: true }));
  return (
    <div class={s.slideGroup} role="group" aria-label="Right pane">
      <For each={props.items}>
        {(item) => (
          <button
            ref={(el) => buttons.set(item, el)}
            type="button"
            class={s.slideSeg}
            aria-pressed={props.value === item}
            onClick={() => props.onChange(item)}
          >
            {item}
          </button>
        )}
      </For>
      <span ref={thumb} class={s.slideThumb} aria-hidden="true" />
    </div>
  );
}

function A6() {
  const [pane, setPane] = createSignal("Preview");
  const [focus, setFocus] = createSignal(false);
  return (
    <Row
      code="A6"
      title="Icon toggle groups"
      note="The white on-segment slides to the new item (default). Non-exclusive toggles fade their fill and cross-fade the glyph."
      actions={
        <Chip on={focus()} onClick={() => setFocus((v) => !v)}>
          {focus() ? "Focus on" : "Focus off"}
        </Chip>
      }
    >
      <div class={s.a6Row}>
        <SlideGroup items={["Preview", "Notes", "Paper"]} value={pane()} onChange={setPane} />
        <div class={s.fillToggles}>
          <Chip on={focus()} onClick={() => setFocus((v) => !v)} label="Focus">
            <Focus size={12} />
          </Chip>
          <Chip on={pane() === "Notes"} onClick={() => setPane(pane() === "Notes" ? "Preview" : "Notes")} label="Pin">
            <Pin size={12} />
          </Chip>
        </div>
      </div>
    </Row>
  );
}

function A7() {
  const [collapsed, setCollapsed] = createSignal(false);
  let sidebar!: HTMLDivElement;
  onMount(() => setInstant(sidebar, { width: 96 }));
  createEffect(on(collapsed, (value) => move(sidebar, { width: value ? 0 : 96 }, "default"), { defer: true }));
  return (
    <Row
      code="A7"
      title="Sidebar collapse / expand"
      note="Keep the current spring. The main column's left edge follows on the same frame."
      actions={
        <Chip on={collapsed()} onClick={() => setCollapsed((v) => !v)}>
          {collapsed() ? "Expand sidebar" : "Collapse sidebar"}
        </Chip>
      }
    >
      <MiniWindow
        title="Thesis"
        side={
          <div ref={sidebar} class={s.collapsingSide}>
            <span class={s.navItem}>Library</span>
            <span class={s.navItem}>Notes</span>
            <span class={s.navItem}>Manuscript</span>
          </div>
        }
      >
        <div class={s.viewContent}>
          <span class={s.viewTitle}>Manuscript</span>
          <Line w="90%" />
          <Line w="72%" />
        </div>
      </MiniWindow>
    </Row>
  );
}

function A8() {
  let trigger!: HTMLButtonElement;
  const [open, setOpen] = createSignal(false);
  const [checked, setChecked] = createSignal("all");
  const options = [
    { id: "all", label: "All papers" },
    { id: "unread", label: "Unread" },
    { id: "annotated", label: "Annotated" },
  ];
  return (
    <Row
      code="A8"
      title="Popovers, menus, Select"
      note="Grow from the trigger; close reverses the same path. The check cross-fades, it does not jump."
      actions={
        <Chip on={open()} onClick={() => setOpen((v) => !v)}>
          {open() ? "Close menu" : "Open menu"}
        </Chip>
      }
    >
      <div class={s.popFixtures}>
        <button ref={trigger} type="button" class={s.anchorButton} onClick={() => setOpen((v) => !v)}>
          Show ▾
        </button>
        <Popover
          open={open()}
          onClose={() => setOpen(false)}
          anchor={() => trigger}
          placement="bottom-start"
          material="menu"
          width={210}
          label="Filter rows"
        >
          <div class={s.popBody}>
            <For each={options}>
              {(option) => (
                <button type="button" class={s.popRow} onClick={() => setChecked(option.id)}>
                  <span class={cx(s.popCheck, checked() === option.id && s.popCheckOn)}>
                    <Check size={12} />
                  </span>
                  {option.label}
                </button>
              )}
            </For>
          </div>
        </Popover>
        <span class={s.anchorNote}>Checked: {checked()}</span>
      </div>
    </Row>
  );
}

function A9() {
  return (
    <Row
      code="A9"
      title="Tooltips"
      note="First tooltip after 600 ms. While one is open, neighbours show at once (warm for 800 ms). Fade only."
    >
      <div class={s.tooltipRow}>
        <Tooltip content="Add a paper">
          <Button variant="secondary">Hover: Add</Button>
        </Tooltip>
        <Tooltip content="Filter & sort">
          <Button variant="secondary">Hover: Filter</Button>
        </Tooltip>
      </div>
    </Row>
  );
}

function MiniSheet(props: { open: boolean; class?: string; children: JSX.Element }) {
  const presence = createPresence(() => props.open, { enter: (el) => enterSheet(el), exit: (el) => exitSheet(el) });
  return (
    <Show when={presence.mounted()}>
      <div ref={presence.ref} class={cx(s.sheetCard, props.class)}>
        {props.children}
      </div>
    </Show>
  );
}

function A10() {
  const [stacked, setStacked] = createSignal(false);
  let scrim!: HTMLDivElement;
  let base!: HTMLDivElement;
  createEffect(
    on(
      stacked,
      (value) => {
        move(base, { scale: value ? 0.98 : 1 }, "default");
        fadeTo(scrim, { opacity: value ? 1 : 0 }, "base");
      },
      { defer: true },
    ),
  );
  return (
    <Row
      code="A10"
      title="Sheets + stacked sheet"
      note="A sheet opened from another sheet: the parent scales to 0.98 and dims, and returns on close."
      actions={
        <Chip on={stacked()} onClick={() => setStacked((v) => !v)}>
          {stacked() ? "Close top sheet" : "Open stacked sheet"}
        </Chip>
      }
    >
      <div class={s.sheetStage}>
        <div ref={scrim} class={s.sheetScrim} />
        <div ref={base} class={s.sheetBase}>
          <span class={s.sheetTitle}>Export paper</span>
          <span class={s.sheetLine}>PDF/A-2b · 42 pages</span>
          <Chip onClick={() => setStacked(true)}>Advanced…</Chip>
        </div>
        <MiniSheet open={stacked()} class={s.sheetTop}>
          <span class={s.sheetTitle}>Advanced options</span>
          <span class={s.sheetLine}>Embed fonts · Keep links</span>
          <Chip onClick={() => setStacked(false)}>Done</Chip>
        </MiniSheet>
      </div>
    </Row>
  );
}

const PALETTE_ROWS = [
  "Open Library",
  "Open Notes",
  "New paper",
  "New note",
  "Export PDF",
  "Toggle sidebar",
  "Focus mode",
  "Settings",
  "Keyboard shortcuts",
  "About Paper Writer",
] as const;

function A11() {
  const [query, setQuery] = createSignal("");
  const results = createMemo(() =>
    PALETTE_ROWS.filter((r) => r.toLowerCase().includes(query().toLowerCase())).slice(0, 6),
  );
  const target = () => `${14 + Math.max(1, results().length) * 27}px`;
  let list!: HTMLDivElement;
  onMount(() => setInstant(list, { height: target() }));
  createEffect(on(results, () => move(list, { height: target() }, "snappy"), { defer: true }));
  return (
    <Row
      code="A11"
      title="⌘K palette"
      note="Enters like a sheet from the top. Result list height follows the count (allowed layout #1); rows cross-fade."
      actions={
        <>
          <Chip onClick={() => setQuery("")}>All results</Chip>
          <Chip onClick={() => setQuery("new")}>Filter “new”</Chip>
        </>
      }
    >
      <div class={s.paletteBox}>
        <div class={s.paletteSearch}>
          <Search size={13} />
          <input
            class={s.paletteInput}
            value={query()}
            placeholder="Search commands"
            aria-label="Search commands"
            onInput={(e) => setQuery(e.currentTarget.value)}
          />
        </div>
        <div ref={list} class={s.paletteList}>
          <Swap key={results().join("|")} class={s.swapFill}>
            {() => (
              <div>
                <For each={results()}>
                  {(row) => <div class={s.paletteRow}>{row}</div>}
                </For>
              </div>
            )}
          </Swap>
        </div>
      </div>
    </Row>
  );
}

function A12() {
  const [cards, setCards] = createSignal([
    { id: 1, title: "Export finished" },
    { id: 2, title: "Version saved" },
    { id: 3, title: "Backup done" },
  ]);
  let stack!: HTMLDivElement;
  const dismissMiddle = () => {
    void flip(stack, () => {
      setCards((prev) => prev.filter((c) => c.id !== 2));
    });
  };
  return (
    <Row
      code="A12"
      title="Toasts"
      note="Enter / exit / swipe stay. When one leaves, the ones below slide up into its place (FLIP). In-place text cross-fades."
      actions={
        <>
          <Chip onClick={() => toast.show({ title: "Export finished", meta: "PDF/A-2b · 42 pages", tone: "success" })}>
            Show real toast
          </Chip>
          <Chip onClick={dismissMiddle}>Dismiss middle</Chip>
        </>
      }
    >
      <div ref={stack} class={s.toastStage}>
        <For each={cards()}>
          {(card) => (
            <div class={s.toastCard} data-flip-key={card.id}>
              <span class={s.toastDot} />
              {card.title}
            </div>
          )}
        </For>
      </div>
    </Row>
  );
}

function A13() {
  const [launching, setLaunching] = createSignal(false);
  let overlay!: HTMLDivElement;
  createEffect(
    on(launching, (value) => {
      if (!value) return;
      queueMicrotask(() => {
        if (!overlay) return;
        setInstant(overlay, { opacity: 1 });
        fadeTo(overlay, { opacity: 0 }, "base").finished.then(() => setLaunching(false), () => setLaunching(false));
      });
    }),
  );
  return (
    <Row
      code="A13"
      title="Launch overlay → first screen"
      note="Overlay fades over the already-rendered screen (fade.base). No second blank frame."
      actions={<Chip onClick={() => setLaunching(true)}>Relaunch</Chip>}
    >
      <div class={s.launchStage}>
        <div class={s.viewContent}>
          <span class={s.viewTitle}>Projects</span>
          <Line w="70%" />
          <Line w="52%" />
        </div>
        <Show when={launching()}>
          <div ref={overlay} class={s.launchOverlay}>
            <span class={s.launchMark}>Paper Writer</span>
          </div>
        </Show>
      </div>
    </Row>
  );
}

export function ShellFixtures() {
  return (
    <>
      <A1 />
      <A2 />
      <A3 />
      <A4 />
      <A5 />
      <A6 />
      <A7 />
      <A8 />
      <A9 />
      <A10 />
      <A11 />
      <A12 />
      <A13 />
    </>
  );
}

export { ZoomFixture, SlideGroup };
