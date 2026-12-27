/**
 * Field-aware block text for the Save as Block sheet (19B).
 *
 * The text is one string; fields are `⟦Name⟧` in it, found only by the Rust
 * rule (`blocks_text_markers`). The UI never scans or shows the markers: it
 * renders literal words and the markers Rust returns as chips.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, type JSX } from "solid-js";
import { t } from "~/i18n";
import type { BlockMarker, BlockSyntax } from "~/ipc/client";
import s from "./fields.module.css";

/** A field definition in the draft: unique name plus optional starting text. */
export type DraftField = { name: string; default: string | null };

/** A UTF-16 range in the block text (CodeMirror / IPC units). */
export type TextSelection = { from: number; to: number };

/** One rendered piece of the text box. */
export type RenderPart =
  | { kind: "text"; text: string }
  | { kind: "mark"; text: string }
  | { kind: "field"; name: string; from: number; to: number };

const marker = (name: string) => `⟦${name}⟧`;

/** Length of one field marker in UTF-16 code units. */
export function markerLength(name: string): number {
  return name.length + 2;
}

/** Literal text and field chips for `text`, with field ranges from Rust. */
export function renderParts(
  text: string,
  markers: readonly BlockMarker[],
  highlight?: TextSelection | null,
): RenderPart[] {
  const out: RenderPart[] = [];
  const sorted = [...markers].sort((a, b) => a.from - b.from);
  let cursor = 0;
  for (const m of sorted) {
    const from = Math.max(cursor, Math.min(m.from, text.length));
    const to = Math.max(from, Math.min(m.to, text.length));
    if (to <= from || m.from < cursor) continue;
    pushText(out, text.slice(cursor, from), cursor, highlight);
    out.push({ kind: "field", name: m.name, from, to });
    cursor = to;
  }
  pushText(out, text.slice(cursor), cursor, highlight);
  return out;
}

function pushText(out: RenderPart[], slice: string, start: number, highlight?: TextSelection | null) {
  if (!slice) return;
  if (!highlight || highlight.to <= start || highlight.from >= start + slice.length) {
    out.push({ kind: "text", text: slice });
    return;
  }
  const hFrom = Math.max(0, highlight.from - start);
  const hTo = Math.min(slice.length, highlight.to - start);
  if (hFrom > 0) out.push({ kind: "text", text: slice.slice(0, hFrom) });
  if (hTo > hFrom) out.push({ kind: "mark", text: slice.slice(hFrom, hTo) });
  if (hTo < slice.length) out.push({ kind: "text", text: slice.slice(hTo) });
}

/** Wrap `from..to` in a field marker; returns the new text and marker range. */
export function wrapSelection(text: string, from: number, to: number, name: string) {
  const next = text.slice(0, from) + marker(name) + text.slice(to);
  return { text: next, from, to: from + markerLength(name) };
}

/** Replace one marker occurrence with literal words. */
export function replaceMarkerOccurrence(text: string, at: TextSelection, replacement: string): string {
  return text.slice(0, at.from) + replacement + text.slice(at.to);
}

/** Rename every occurrence of `oldName` to `newName`, from the back so ranges stay valid. */
export function renameMarkers(text: string, markers: readonly BlockMarker[], oldName: string, newName: string): string {
  let next = text;
  const hits = markers.filter((m) => m.name === oldName).sort((a, b) => b.from - a.from);
  for (const m of hits) next = next.slice(0, m.from) + marker(newName) + next.slice(m.to);
  return next;
}

/** Length of the source text a DOM node stands for (chip = its marker). */
function sourceLength(node: Node): number {
  if (node.nodeType === Node.TEXT_NODE) return (node as Text).data.length;
  if (node.nodeType !== Node.ELEMENT_NODE) return 0;
  const el = node as HTMLElement;
  if (el.dataset.markerName !== undefined) return markerLength(el.dataset.markerName);
  if (el.tagName === "BR") return 1;
  let n = 0;
  for (const c of el.childNodes) n += sourceLength(c);
  return n;
}

/** UTF-16 offset in the source text where `target` starts, or null if outside `root`. */
export function lengthBefore(root: HTMLElement, target: Node): number | null {
  if (target === root) return 0;
  let acc = 0;
  let found = false;
  const walk = (n: Node) => {
    if (found) return;
    if (n === target) {
      found = true;
      return;
    }
    if (n.nodeType === Node.TEXT_NODE) {
      acc += (n as Text).data.length;
      return;
    }
    if (n.nodeType !== Node.ELEMENT_NODE) return;
    const el = n as HTMLElement;
    if (el.dataset.markerName !== undefined) {
      acc += markerLength(el.dataset.markerName);
      return;
    }
    if (el.tagName === "BR") {
      acc += 1;
      return;
    }
    for (const c of el.childNodes) {
      walk(c);
      if (found) return;
    }
  };
  walk(root);
  return found ? acc : null;
}

function insideChip(root: HTMLElement, node: Node): boolean {
  const el = node.nodeType === Node.ELEMENT_NODE ? (node as HTMLElement) : node.parentElement;
  const chip = el?.closest?.("[data-marker-name]");
  return !!chip && root.contains(chip);
}

/** Source offset of a DOM point (container + offset), or null inside a chip. */
export function pointOffset(root: HTMLElement, node: Node, offset: number): number | null {
  if (insideChip(root, node)) return null;
  if (node === root) {
    let sum = 0;
    for (let i = 0; i < offset && i < root.childNodes.length; i++) sum += sourceLength(root.childNodes[i]!);
    return sum;
  }
  if (node.nodeType === Node.TEXT_NODE) {
    const base = lengthBefore(root, node);
    return base == null ? null : base + offset;
  }
  if (node.nodeType === Node.ELEMENT_NODE) {
    const base = lengthBefore(root, node);
    if (base == null) return null;
    let sum = base;
    for (let i = 0; i < offset && i < node.childNodes.length; i++) sum += sourceLength(node.childNodes[i]!);
    return sum;
  }
  return null;
}

/** Current source text of an editor DOM (chips become their markers). */
export function serializeEditor(root: HTMLElement): string {
  let out = "";
  const walk = (node: Node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      out += (node as Text).data;
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const el = node as HTMLElement;
    if (el.dataset.markerName !== undefined) {
      out += marker(el.dataset.markerName);
      return;
    }
    if (el.tagName === "BR") {
      out += "\n";
      return;
    }
    if (el.tagName === "DIV" || el.tagName === "P") {
      if (out.length > 0 && !out.endsWith("\n")) out += "\n";
      for (const c of el.childNodes) walk(c);
      return;
    }
    for (const c of el.childNodes) walk(c);
  };
  for (const c of root.childNodes) walk(c);
  return out;
}

export type TextAreaProps = {
  text: string;
  markers: readonly BlockMarker[];
  syntax: BlockSyntax;
  /** Edit mode: the typist can change literal words. New mode: read-only text. */
  editable: boolean;
  /** Increment to re-render the DOM from `text` + `markers` (not on typing). */
  revision: number;
  highlight?: TextSelection | null;
  ariaLabel: string;
  ariaReadonly?: boolean;
  onTextChange: (text: string) => void;
  onSelectionChange: (selection: TextSelection | null) => void;
  onChipClick: (at: TextSelection & { name: string }) => void;
};

/**
 * Text box with chips. Typing stays inside one DOM (no re-render per key);
 * field actions bump `revision` so chips come back from Rust's markers.
 */
export function TextArea(props: TextAreaProps): JSX.Element {
  let editor: HTMLDivElement | undefined;
  const initial = { text: props.text, markers: props.markers, highlight: props.highlight ?? null };
  const [view, setView] = createSignal(initial);
  // `props.revision` is owned by the sheet: 0 on mount, +1 after field actions.
  createEffect(
    on(
      () => props.revision,
      () => setView({ text: props.text, markers: props.markers, highlight: props.highlight ?? null }),
      { defer: true },
    ),
  );
  const parts = createMemo(() => renderParts(view().text, view().markers, view().highlight));

  const syncText = () => {
    if (!editor || !props.editable) return;
    props.onTextChange(serializeEditor(editor));
  };

  const insertPlainText = (text: string) => {
    if (!editor || !props.editable) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    if (!editor.contains(range.commonAncestorContainer)) return;
    range.deleteContents();
    const node = document.createTextNode(text);
    range.insertNode(node);
    range.setStartAfter(node);
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
    syncText();
  };

  const reportSelection = () => {
    if (!editor) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    if (!editor.contains(range.startContainer) || !editor.contains(range.endContainer)) return;
    if (range.collapsed) {
      props.onSelectionChange(null);
      return;
    }
    const from = pointOffset(editor, range.startContainer, range.startOffset);
    const to = pointOffset(editor, range.endContainer, range.endOffset);
    if (from == null || to == null) {
      props.onSelectionChange(null);
      return;
    }
    const a = Math.min(from, to);
    const b = Math.max(from, to);
    props.onSelectionChange(b > a ? { from: a, to: b } : null);
  };

  onMount(() => {
    document.addEventListener("selectionchange", reportSelection);
    onCleanup(() => document.removeEventListener("selectionchange", reportSelection));
    if (props.editable && editor) {
      editor.focus();
      const range = document.createRange();
      range.selectNodeContents(editor);
      range.collapse(false);
      const sel = window.getSelection();
      if (sel) {
        sel.removeAllRanges();
        sel.addRange(range);
      }
    }
  });

  const onBeforeInput = (e: InputEvent) => {
    if (!props.editable) {
      e.preventDefault();
      return;
    }
    if (e.inputType === "insertParagraph" || e.inputType === "insertLineBreak") {
      e.preventDefault();
      insertPlainText("\n");
    } else if (e.inputType === "insertFromPaste" || e.inputType === "insertFromDrop") {
      e.preventDefault();
      insertPlainText(e.dataTransfer?.getData("text/plain") ?? e.data ?? "");
    }
  };

  const onPaste = (e: ClipboardEvent) => {
    e.preventDefault();
    if (props.editable) insertPlainText(e.clipboardData?.getData("text/plain") ?? "");
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!props.editable) return;
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      insertPlainText("\n");
    }
  };

  const openChip = (e: MouseEvent | KeyboardEvent, name: string, fallback: TextSelection) => {
    e.preventDefault();
    e.stopPropagation();
    const target = e.currentTarget as HTMLElement;
    const before = editor ? lengthBefore(editor, target) : null;
    const from = before ?? fallback.from;
    props.onChipClick({ name, from, to: from + markerLength(name) });
  };

  return (
    <div
      ref={editor}
      class={`${s.box} ${props.editable ? s.editable : ""} ${props.syntax === "plain" ? "" : s.mono}`}
      contentEditable={true}
      role="textbox"
      aria-multiline="true"
      aria-readonly={props.ariaReadonly ?? !props.editable}
      aria-label={props.ariaLabel}
      spellcheck={false}
      data-block-text
      style={{ "max-height": "240px", "overflow-y": "auto" }}
      onInput={syncText}
      onBeforeInput={onBeforeInput}
      onPaste={onPaste}
      onKeyDown={onKeyDown}
      onKeyUp={reportSelection}
      onMouseUp={reportSelection}
    >
      <For each={parts()}>
        {(part) => {
          if (part.kind === "text") return part.text;
          if (part.kind === "mark") return <mark class={s.selected}>{part.text}</mark>;
          const at = { from: part.from, to: part.to };
          return (
            <button
              type="button"
              class={s.chip}
              contentEditable={false}
              data-marker-name={part.name}
              aria-label={t("blocks.field.chipLabel", { name: part.name })}
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => openChip(e, part.name, at)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") openChip(e, part.name, at);
              }}
            >
              {part.name}
            </button>
          );
        }}
      </For>
    </div>
  );
}
