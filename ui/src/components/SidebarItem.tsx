import { For, onCleanup, Show, type JSX } from "solid-js";
import { Check } from "~/design/icons";
import { bindPress, Swap } from "~/design/motion";
import { ComingSoonPill } from "./Pill";
import { createId, cx } from "./lib/overlay";
import s from "./SidebarItem.module.css";

export type SidebarItemProps = {
  /** Nav id; the shell's sliding selection pill measures `[data-nav-id]`. */
  id: string;
  icon?: JSX.Element;
  label: string;
  /** Right-aligned count or version ("128", "v24") in the 40 px meta slot. */
  count?: string | number | null;
  selected?: boolean;
  onSelect?: () => void;
  disabled?: boolean;
  comingSoon?: boolean;
  /**
   * Draw the white selected background on the item itself. Off in the shell
   * sidebar (one shared sliding pill), on for standalone lists (settings nav).
   */
  ownPill?: boolean;
  shortcut?: string;
  /** Trailing 6 px accent dot (Settings › General while an update waits). */
  dot?: boolean;
};

/**
 * Sidebar nav row (C7): 28 high, padding-x 8, gap 8, icon slot 18. Selected =
 * white pill + filled `#1D1D1F` icon; the label stays black at 400.
 */
export function SidebarItem(props: SidebarItemProps) {
  const inert = () => !!(props.disabled || props.comingSoon);
  return (
    <button
      type="button"
      data-nav-id={props.id}
      class={cx(s.item, props.selected && s.selected, props.ownPill && s.ownPill, inert() && s.inert)}
      aria-current={props.selected ? "page" : undefined}
      aria-disabled={inert() || undefined}
      aria-keyshortcuts={props.shortcut}
      onClick={() => !inert() && props.onSelect?.()}
    >
      <span class={s.icon}>{props.icon}</span>
      <span class={s.label}>{props.label}</span>
      <Show when={props.comingSoon}>
        <ComingSoonPill />
      </Show>
      <Show when={props.dot}>
        {/* Inline token: sidebar CSS stays accent-free (selection is never blue). */}
        <span class={s.dot} style={{ background: "var(--c-accent)" }} aria-hidden="true" />
      </Show>
      <Show when={props.count !== undefined}>
        <span class={s.count}>
          {/* D3: meta changes ("v24 → v25") cross-fade with y 4→0. */}
          <Swap key={String(props.count ?? "")} from={{ y: 4 }} class={s.countSwap}>
            {() => props.count ?? ""}
          </Swap>
        </span>
      </Show>
    </button>
  );
}

export type SidebarSectionProps = {
  title: string;
  /** Trailing header control, shown on hover (COLLECTIONS "+"). */
  action?: JSX.Element;
  class?: string;
  children: JSX.Element;
};

/** Eyebrow + rows (gap 1), e.g. RESEARCH, PROJECTS, COLLECTIONS. */
export function SidebarSection(props: SidebarSectionProps) {
  const id = createId("sbs");
  return (
    <div role="group" aria-labelledby={id} class={cx(s.section, props.class)}>
      <div class={s.heading}>
        <span id={id}>{props.title}</span>
        {props.action}
      </div>
      {props.children}
    </div>
  );
}

/** Hover-revealed header button of a section (COLLECTIONS "+ New collection"). */
export function SectionAction(props: { label: string; icon: JSX.Element; onClick: (el: HTMLButtonElement) => void }) {
  return (
    <button
      ref={(el) => onCleanup(bindPress(el))}
      type="button"
      class={s.headingAction}
      aria-label={props.label}
      title={props.label}
      onClick={(e) => props.onClick(e.currentTarget)}
    >
      {props.icon}
    </button>
  );
}

export type CollectionRowProps = {
  /** `data-collection-id` (drop target of dragged Library rows). */
  id?: string;
  /** A dragged paper is over this row. */
  dropTarget?: boolean;
  onContextMenu?: (e: MouseEvent) => void;
  label: string;
  count?: number | string;
  /** Dot color (CSS value); `null` = outlined ring ("To Read"). */
  color: string | null;
  selected?: boolean;
  onSelect?: () => void;
};

/** COLLECTIONS row (01A): 26 high, 8 px dot, label `--c-text-2`, count `--c-text-4`. */
export function CollectionRow(props: CollectionRowProps) {
  return (
    <button
      type="button"
      class={cx(s.row, props.selected && s.rowSelected, props.dropTarget && s.rowDrop)}
      aria-pressed={props.selected ?? false}
      data-collection-id={props.id}
      onClick={() => props.onSelect?.()}
      onContextMenu={(e) => {
        if (!props.onContextMenu) return;
        e.preventDefault();
        props.onContextMenu(e);
      }}
    >
      <span class={s.icon}>
        <span class={cx(s.dot, props.color === null && s.ring)} style={props.color ? { background: props.color } : undefined} />
      </span>
      <span class={s.rowLabel}>{props.label}</span>
      <span class={s.rowCount}>{props.count ?? ""}</span>
    </button>
  );
}

export type OutlineChapter = {
  number: number;
  title: string;
  done?: boolean;
  /** 0–1 share written; shown as "60%" on the current chapter. */
  progress?: number | null;
  current?: boolean;
  /** Sub-headings shown under the current chapter ("3.1 Sequence vs. token"). */
  sections?: string[];
};

/**
 * A document part the user writes (Abstract, Acknowledgements, Appendix …) in
 * the OUTLINE, in reading order before/after the chapters. No number.
 */
export type OutlinePart = {
  key: string;
  title: string;
  current?: boolean;
  /** Sub-rows while current: one per language file ("English", "Deutsch"). */
  sections?: string[];
};

export function OutlinePartRow(props: { part: OutlinePart; onSelect?: () => void; onSelectSection?: (i: number) => void }) {
  return (
    <>
      <button
        type="button"
        class={cx(s.row, s.outline, props.part.current && s.current)}
        aria-current={props.part.current ? "location" : undefined}
        data-outline-part={props.part.key}
        onClick={() => props.onSelect?.()}
      >
        <span class={s.number} aria-hidden="true" />
        <span class={s.rowLabel}>{props.part.title}</span>
      </button>
      <Show when={props.part.current && props.part.sections?.length}>
        <div class={s.sections}>
          <For each={props.part.sections}>
            {(sec, i) => (
              <button type="button" class={s.sectionRow} onClick={() => props.onSelectSection?.(i())}>
                {sec}
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}

/** OUTLINE row (03A): number slot, title, ✓ when done or "60%" when current. */
export function OutlineRow(props: {
  chapter: OutlineChapter;
  onSelect?: () => void;
  onSelectSection?: (i: number) => void;
  onContextMenu?: (e: MouseEvent) => void;
  onPointerDown?: (e: PointerEvent, row: HTMLElement) => void;
}) {
  return (
    <>
      <button
        type="button"
        class={cx(s.row, s.outline, props.chapter.current && s.current)}
        aria-current={props.chapter.current ? "location" : undefined}
        data-outline-row={props.chapter.number}
        onClick={() => props.onSelect?.()}
        onContextMenu={(e) => {
          if (!props.onContextMenu) return;
          e.preventDefault();
          props.onContextMenu(e);
        }}
        onPointerDown={(e) => props.onPointerDown?.(e, e.currentTarget)}
      >
        <span class={s.number}>{props.chapter.number}</span>
        <span class={s.rowLabel}>{props.chapter.title}</span>
        <Show
          when={props.chapter.current && props.chapter.progress != null}
          fallback={
            <Show when={props.chapter.done}>
              <Check size={12} strokeWidth={1.5} color="var(--c-success)" />
            </Show>
          }
        >
          <span class={s.percent}>{Math.round((props.chapter.progress ?? 0) * 100)}%</span>
        </Show>
      </button>
      <Show when={props.chapter.current && props.chapter.sections?.length}>
        <div class={s.sections} data-outline-sections={props.chapter.number}>
          <For each={props.chapter.sections}>
            {(sec, i) => (
              <button type="button" class={s.sectionRow} onClick={() => props.onSelectSection?.(i())}>
                {sec}
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}
