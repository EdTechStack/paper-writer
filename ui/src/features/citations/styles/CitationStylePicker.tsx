/**
 * Citation style picker (Issue 11 §7, boards 18A/18B/18C + 18J):
 * list of styles on the left, full-height A4 sample page on the right.
 * No frame of its own: the sheet and New Project compose the same parts.
 */
import { createEffect, createMemo, createSignal, For, on, Show } from "solid-js";
import { t } from "~/i18n";
import type { CitationKind, CitationStyle, EngineKind } from "~/ipc/client";
import { cx } from "~/components/lib/overlay";
import type { ExamplePart } from "./examples";
import {
  buildGroups,
  TEMPLATE_DEFAULT,
  type CslError,
  type OwnStyleFile,
  type PickerRowData,
} from "./model";
import s from "./CitationStylePicker.module.css";

/** Render marked example parts: colour + underline for who/year/page; italic for titles. */
export function ExampleParts(props: { parts: readonly ExamplePart[] }) {
  return (
    <For each={props.parts}>
      {(p) => (
        <span
          class={cx(
            p.part === "who" && s.who,
            p.part === "year" && s.year,
            p.part === "page" && s.page,
            (p.italic || p.part === "title") && s.italic,
            p.sup && s.sup,
          )}
        >
          {p.text}
        </span>
      )}
    </For>
  );
}

/** Full-height A4 sample page with the legend (right half of 18A/18J). */
export function StylePage(props: { row?: PickerRowData; class?: string }) {
  const p = () => props.row?.page;
  const notes = () => !!p()?.footnotes?.length;
  return (
    <div class={cx(s.pageHalf, props.class)} data-style-page={props.row?.id}>
      <div class={s.legendRow}>
        <div class={s.legend}>
          <span class={s.withStyle}>{t("citations.picker.with", { name: props.row?.name ?? "" })}</span>
          <div class={s.colours}>
            <span class={s.coloursLabel}>{t("citations.picker.legend.colours")}</span>
            <span class={cx(s.legendWho)}>{t("citations.picker.legend.who")}</span>
            <span class={cx(s.legendYear)}>{t("citations.picker.legend.year")}</span>
            <span class={cx(s.legendPage)}>{t("citations.picker.legend.page")}</span>
          </div>
        </div>
      </div>
      <div class={s.a4} classList={{ [s.a4Notes!]: notes() }}>
        <Show
          when={p()}
          fallback={<div class={s.noSample}>{t("citations.picker.noSample")}</div>}
        >
          {(page) => (
            <>
              <div class={s.pageText}><ExampleParts parts={page().text} /></div>
              <div class={s.pagePara}><ExampleParts parts={page().multi} /></div>
              <div class={s.blockQuote}><ExampleParts parts={page().quote} /></div>
              <div class={s.emptySpace} />
              <div class={s.refs}>
                <div class={s.refsTitle}>{t("citations.picker.references")}</div>
                <For each={page().references}>
                  {(ref) => (
                    <div class={s.refRow} classList={{ [s.refRowNotes!]: notes() }}>
                      <Show when={ref.label}>
                        <span class={s.refLabel}>{ref.label}</span>
                      </Show>
                      <div class={cx(s.refText, notes() && s.refHanging)}>
                        <ExampleParts parts={ref.parts} />
                      </div>
                    </div>
                  )}
                </For>
              </div>
              <Show when={notes()}>
                <div class={s.footnotes}>
                  <div class={s.footnoteRule} />
                  <For each={page().footnotes ?? []}>
                    {(fn) => (
                      <div class={s.footnote}>
                        <ExampleParts parts={fn} />
                      </div>
                    )}
                  </For>
                </div>
              </Show>
            </>
          )}
        </Show>
      </div>
    </div>
  );
}

export type CitationStylePickerProps = {
  engine: EngineKind;
  /** Full style table (`citations_styles`); filtered to the engine here. */
  styles: readonly CitationStyle[];
  /** Applied style id; `null` = no known style chosen (18A side frame). */
  current: string | null;
  currentStyle?: { id: string; name: string; kind: CitationKind } | null;
  templateDefault?: string | null;
  /** Template sets the style (18C): every row greyed out, nothing selectable. */
  locked?: boolean;
  hintStyle?: string | null;
  ownFiles?: readonly OwnStyleFile[];
  mode?: "document" | "default" | "new-project";
  /** Controlled pointed row (deep links); otherwise internal. */
  pointAt?: string | null;
  onPoint?: (id: string | null) => void;
  onSelect?: (id: string) => void;
  onAddFile?: () => void;
  addError?: CslError | null;
  onChooseAnother?: () => void;
  label?: string;
  class?: string;
};

export type StyleListProps = {
  engine: EngineKind;
  styles: readonly CitationStyle[];
  current: string | null;
  currentStyle?: { id: string; name: string; kind: CitationKind } | null;
  templateDefault?: string | null;
  locked?: boolean;
  hintStyle?: string | null;
  ownFiles?: readonly OwnStyleFile[];
  mode?: "document" | "default" | "new-project";
  /** Controlled pointed row; otherwise internal. */
  pointed?: string | null;
  onPoint?: (id: string | null) => void;
  onSelect?: (id: string) => void;
  onAddFile?: () => void;
  addError?: CslError | null;
  onChooseAnother?: () => void;
  label?: string;
};

/** The left half: grouped radio rows, hint badge, add file row and "Not sure?". */
export function StyleList(props: StyleListProps) {
  const [internal, setInternal] = createSignal<string | null>(null);
  const pointed = () => props.pointed !== undefined ? props.pointed : internal();
  const groups = createMemo(() =>
    buildGroups({
      engine: props.engine,
      styles: props.styles,
      current: props.current,
      currentStyle: props.currentStyle,
      templateDefault: props.templateDefault,
      locked: props.locked,
      hintStyle: props.hintStyle,
      ownFiles: props.ownFiles,
      mode: props.mode,
    }),
  );
  const rows = createMemo(() => groups().flatMap((g) => g.rows));
  const rowById = (id: string | null) => rows().find((r) => r.id === id);
  const selectable = createMemo(() => rows().filter((r) => !r.disabled));
  const checkedId = () => rows().find((r) => r.checked)?.id ?? null;
  const preview = (id: string | null) => {
    setInternal(id);
    props.onPoint?.(id);
  };
  const rowEls = new Map<string, HTMLDivElement>();
  const choose = (row: PickerRowData | undefined) => {
    if (!row || row.disabled || props.locked) return;
    props.onSelect?.(row.id);
  };
  const focusRow = (id: string) => {
    preview(id);
    rowEls.get(id)?.focus({ preventScroll: true });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (props.locked) return;
    const list = selectable();
    if (!list.length) return;
    const currentId = pointed() ?? checkedId() ?? list[0]!.id;
    const at = Math.max(0, list.findIndex((r) => r.id === currentId));
    let next: PickerRowData | undefined;
    if (e.key === "ArrowDown" || e.key === "ArrowRight") next = list[(at + 1) % list.length];
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = list[(at - 1 + list.length) % list.length];
    else if (e.key === "Home") next = list[0];
    else if (e.key === "End") next = list[list.length - 1];
    else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      choose(rowById(currentId));
      return;
    }
    if (next) {
      e.preventDefault();
      focusRow(next.id);
    }
  };
  const rovingId = () => pointed() ?? checkedId() ?? selectable()[0]?.id ?? null;
  return (
    <div class={s.listHalf}>
      <div
        role="radiogroup"
        aria-label={props.label ?? t("citations.picker.title")}
        aria-disabled={props.locked || undefined}
        class={s.list}
        onKeyDown={onKeyDown}
        onPointerLeave={(e) => {
          if (props.locked) return;
          if (!(e.currentTarget as HTMLElement).contains(document.activeElement)) preview(null);
        }}
      >
        <For each={groups()}>
          {(g) => (
            <>
              <Show when={g.title}>
                <div class={s.groupTitle}>{g.title}</div>
              </Show>
              <For each={g.rows}>
                {(r) => (
                  <>
                    <div
                      ref={(el) => rowEls.set(r.id, el)}
                      role="radio"
                      aria-checked={r.checked}
                      aria-disabled={r.disabled || undefined}
                      aria-label={r.aria}
                      tabIndex={!r.disabled && r.id === rovingId() ? 0 : -1}
                      class={s.row}
                      classList={{
                        [s.selected!]: r.checked && !props.locked,
                        [s.pointed!]: !r.checked && r.id === pointed() && !props.locked,
                        [s.lockedCurrent!]: r.lockedCurrent,
                        [s.disabled!]: r.disabled && !r.lockedCurrent,
                      }}
                      onClick={() => choose(r)}
                      onFocus={() => {
                        if (!props.locked && !r.disabled) preview(r.id);
                      }}
                      onPointerEnter={() => {
                        if (!props.locked && !r.disabled) preview(r.id);
                      }}
                    >
                      <span class={s.radio} aria-hidden="true">
                        <span class={s.radioDot} />
                      </span>
                      <span class={s.styleName}>{r.name}</span>
                      <span class={s.styleExample}>
                        <ExampleParts parts={r.example} />
                      </span>
                      <Show when={r.badge}>
                        {(b) => (
                          <span
                            class={cx(
                              s.badge,
                              b().tone === "hint" && s.badgeHint,
                              (b().tone === "default" || b().tone === "template") && s.badgeGrey,
                            )}
                          >
                            {b().text}
                          </span>
                        )}
                      </Show>
                    </div>
                    <Show when={r.ownFile}>
                      <div class={s.ownFile}>{r.ownFile}</div>
                    </Show>
                  </>
                )}
              </For>
            </>
          )}
        </For>
        <Show when={props.engine === "typst" && !props.locked && props.mode !== "default" && props.onAddFile}>
          <button type="button" class={s.addRow} onClick={() => props.onAddFile?.()}>
            <span class={s.plus} aria-hidden="true">+</span>
            <span class={s.addLabel}>{t("citations.picker.addFile")}</span>
            <span class={s.addExt}>{t("citations.picker.addFileExt")}</span>
          </button>
        </Show>
        <Show when={props.addError}>
          {(err) => (
            <div class={s.errorCard} role="alert">
              <div class={s.errorTitle}>{err().title}</div>
              <div class={s.errorBody}>{err().body}</div>
              <Show when={props.onChooseAnother}>
                <button type="button" class={s.errorAction} onClick={() => props.onChooseAnother?.()}>
                  {t("citations.picker.chooseAnother")}
                </button>
              </Show>
            </div>
          )}
        </Show>
        <Show when={!props.locked && props.mode !== "default"}>
          <div class={s.notSure}>{t("citations.picker.notSure")}</div>
        </Show>
      </div>
    </div>
  );
}

/** One style picker: list + sample page (the shared inner of 18A/18B/18C/18J). */
export function CitationStylePicker(props: CitationStylePickerProps) {
  const [pointed, setPointed] = createSignal<string | null>(props.pointAt ?? null);
  createEffect(
    on(
      () => props.pointAt,
      (v) => {
        if (v !== undefined) setPointed(v);
      },
      { defer: true },
    ),
  );
  const groups = createMemo(() =>
    buildGroups({
      engine: props.engine,
      styles: props.styles,
      current: props.current,
      currentStyle: props.currentStyle,
      templateDefault: props.templateDefault,
      locked: props.locked,
      hintStyle: props.hintStyle,
      ownFiles: props.ownFiles,
      mode: props.mode,
    }),
  );
  const rows = createMemo(() => groups().flatMap((g) => g.rows));
  const pageRow = createMemo<PickerRowData | undefined>(() => {
    const pointedRow = rows().find((r) => r.id === pointed() && r.page);
    if (pointedRow) return pointedRow;
    const checked = rows().find((r) => r.checked && r.id !== TEMPLATE_DEFAULT && r.page);
    if (checked) return checked;
    return rows().find((r) => r.page);
  });
  return (
    <div class={cx(s.picker, props.locked && s.locked, props.class)}>
      <StyleList
        engine={props.engine}
        styles={props.styles}
        current={props.current}
        currentStyle={props.currentStyle}
        templateDefault={props.templateDefault}
        locked={props.locked}
        hintStyle={props.hintStyle}
        ownFiles={props.ownFiles}
        mode={props.mode}
        pointed={pointed()}
        onPoint={(id) => {
          setPointed(id);
          props.onPoint?.(id);
        }}
        onSelect={props.onSelect}
        onAddFile={props.onAddFile}
        addError={props.addError}
        onChooseAnother={props.onChooseAnother}
        label={props.label}
      />
      <StylePage row={pageRow()} />
    </div>
  );
}
