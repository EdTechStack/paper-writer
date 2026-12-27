/**
 * Field-aware block text for the Save as Block sheet (19B).
 *
 * The text is one string; fields are `⟦Name⟧` in it, found only by the Rust
 * rule (`blocks_text_markers`). The UI never scans or shows the markers: it
 * renders literal words and the markers Rust returns as chips.
 *
 * The box is built by hand with `replaceChildren` (never Solid-managed): the
 * browser inserts text nodes, `<div>`s and `<br>`s while typing, so Solid must
 * not keep a node list of its own for the box.
 */
import { createEffect, on, onCleanup, onMount, type JSX } from "solid-js";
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
const CARET = "\u200B";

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

// ── DOM <-> source text ─────────────────────────────────────────────────────

const isCaret = (el: Element) => (el as HTMLElement).dataset.caret !== undefined;
const isBr = (el: Element) => el.tagName === "BR";
const isBlock = (el: Element) => el.tagName === "DIV" || el.tagName === "P" || el.tagName === "LI";
const isChip = (el: Element) => (el as HTMLElement).dataset.markerName !== undefined;

/** Length of the source text a DOM node stands for (chip = its marker). */
function sourceLength(node: Node): number {
  if (node.nodeType === Node.TEXT_NODE) return (node as Text).data.length;
  if (node.nodeType !== Node.ELEMENT_NODE) return 0;
  const el = node as HTMLElement;
  if (isCaret(el)) return 0;
  if (isChip(el)) return markerLength(el.dataset.markerName!);
  if (isBr(el)) return 1;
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
    if (isCaret(el)) return;
    if (isChip(el)) {
      acc += markerLength(el.dataset.markerName!);
      return;
    }
    if (isBr(el)) {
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

/** Lines of a block element; a single placeholder `<br>` is one empty line. */
function blockLines(block: Element): string[] {
  const kids = Array.from(block.childNodes).filter(
    (n) => !(n.nodeType === Node.TEXT_NODE && (n as Text).data === "") && !(n.nodeType === Node.ELEMENT_NODE && isCaret(n as Element)),
  );
  if (kids.length === 0) return [""];
  if (kids.length === 1 && kids[0]!.nodeType === Node.ELEMENT_NODE && isBr(kids[0] as Element)) return [""];
  const lines = containerLines(block);
  return lines.length ? lines : [""];
}

function containerLines(container: Node): string[] {
  const lines: string[] = [];
  let current = "";
  let lastWasBreak = false;
  let any = false;

  const visit = (n: Node) => {
    if (n.nodeType === Node.TEXT_NODE) {
      const text = (n as Text).data;
      if (text) {
        current += text;
        lastWasBreak = false;
        any = true;
      }
      return;
    }
    if (n.nodeType !== Node.ELEMENT_NODE) return;
    const el = n as HTMLElement;
    if (isCaret(el)) return;
    if (isChip(el)) {
      current += marker(el.dataset.markerName!);
      lastWasBreak = false;
      any = true;
      return;
    }
    if (isBr(el)) {
      lines.push(current);
      current = "";
      lastWasBreak = true;
      any = true;
      return;
    }
    if (isBlock(el)) {
      if (current.length > 0) {
        lines.push(current);
        current = "";
      }
      lines.push(...blockLines(el));
      lastWasBreak = false;
      any = true;
      return;
    }
    for (const c of el.childNodes) visit(c);
  };

  for (const c of container.childNodes) visit(c);
  if (current.length > 0) lines.push(current);
  else if (lastWasBreak) lines.push("");
  return any ? lines : [];
}

/**
 * Current source text of an editor DOM (chips become their markers). Browser
 * `<div>` lines and `<br>` breaks become single newlines; a placeholder `<br>`
 * adds no extra line.
 */
export function serializeEditor(root: HTMLElement): string {
  const kids = Array.from(root.childNodes).filter(
    (n) => !(n.nodeType === Node.ELEMENT_NODE && isCaret(n as Element)),
  );
  if (kids.length === 0) return "";
  if (kids.length === 1 && kids[0]!.nodeType === Node.ELEMENT_NODE && isBr(kids[0] as Element)) return "";
  return containerLines(root).join("\n");
}

// ── Editor DOM built by hand ────────────────────────────────────────────────

type BuildHandlers = {
  onChipClick: (at: TextSelection & { name: string }) => void;
};

function buildEditor(
  editor: HTMLDivElement,
  text: string,
  markers: readonly BlockMarker[],
  highlight: TextSelection | null,
  handlers: BuildHandlers,
) {
  const nodes: Node[] = [];
  for (const part of renderParts(text, markers, highlight)) {
    if (part.kind === "text") {
      nodes.push(document.createTextNode(part.text));
    } else if (part.kind === "mark") {
      const mark = document.createElement("mark");
      mark.className = s.selected ?? "";
      mark.textContent = part.text;
      nodes.push(mark);
    } else {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = s.chip ?? "";
      btn.contentEditable = "false";
      btn.dataset.markerName = part.name;
      btn.setAttribute("aria-label", t("blocks.field.chipLabel", { name: part.name }));
      btn.textContent = part.name;
      const at = { from: part.from, to: part.to };
      const open = (e: Event) => {
        e.preventDefault();
        e.stopPropagation();
        const before = lengthBefore(editor, btn);
        const from = before ?? at.from;
        handlers.onChipClick({ name: part.name, from, to: from + markerLength(part.name) });
      };
      btn.addEventListener("mousedown", (e) => e.preventDefault());
      btn.addEventListener("click", open);
      btn.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") open(e);
      });
      nodes.push(btn);
    }
  }
  editor.replaceChildren(...nodes);
}

/** True when some piece of source text or chip follows `node` inside `root`. */
function hasContentAfter(root: HTMLElement, node: Node): boolean {
  let after = false;
  let found = false;
  const walk = (n: Node) => {
    if (found) return;
    if (after) {
      if (n.nodeType === Node.TEXT_NODE && (n as Text).data.length > 0) {
        found = true;
        return;
      }
      if (n.nodeType === Node.ELEMENT_NODE) {
        const el = n as HTMLElement;
        if (isCaret(el)) return;
        if (isChip(el)) {
          found = true;
          return;
        }
        for (const c of el.childNodes) {
          walk(c);
          if (found) return;
        }
      }
      return;
    }
    if (n === node) {
      after = true;
      return;
    }
    if (n.nodeType === Node.ELEMENT_NODE && !isCaret(n as Element)) {
      for (const c of n.childNodes) {
        walk(c);
        if (found) return;
      }
    }
  };
  for (const c of root.childNodes) {
    walk(c);
    if (found) return true;
  }
  return found;
}

export type TextAreaProps = {
  text: string;
  markers: readonly BlockMarker[];
  syntax: BlockSyntax;
  /** Edit mode: the typist can change literal words. New mode: read-only text. */
  editable: boolean;
  /** Increment to re-render the DOM from `text` + `markers`. */
  revision: number;
  highlight?: TextSelection | null;
  ariaLabel: string;
  ariaReadonly?: boolean;
  onTextChange: (text: string) => void;
  onSelectionChange: (selection: TextSelection | null) => void;
  onChipClick: (at: TextSelection & { name: string }) => void;
};

/**
 * Text box with chips. The box content is built imperatively on mount and on
 * every `revision`; while typing, the browser's own undoable edits stay.
 */
export function TextArea(props: TextAreaProps): JSX.Element {
  let editor: HTMLDivElement | undefined;

  const rebuild = () => {
    if (!editor) return;
    buildEditor(editor, props.text, props.markers, props.highlight ?? null, { onChipClick: props.onChipClick });
  };

  // Rebuild on every field action or external text change (not while typing).
  createEffect(
    on(
      () => props.revision,
      () => rebuild(),
      { defer: true },
    ),
  );

  const syncText = () => {
    if (!editor) return;
    if (!props.editable) {
      // Read-only: dead keys and IME composition can sneak past `beforeinput`
      // in WebKit; put the text back.
      rebuild();
      return;
    }
    props.onTextChange(serializeEditor(editor));
  };

  const insertAtSelection = (text: string) => {
    if (!editor || !props.editable) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    if (!editor.contains(range.commonAncestorContainer)) return;
    let handled = false;
    if (typeof document.execCommand === "function") {
      try {
        handled = document.execCommand("insertText", false, text);
      } catch {
        handled = false;
      }
    }
    if (!handled) {
      range.deleteContents();
      const node = document.createTextNode(text);
      range.insertNode(node);
      let next: Node = node;
      if (text.endsWith("\n") && !hasContentAfter(editor, node)) {
        // A newline at the very end needs a line box for the caret (the browser
        // paths add a <div>/<br> themselves); the placeholder is not saved.
        const span = document.createElement("span");
        span.dataset.caret = "true";
        span.textContent = CARET;
        node.parentNode?.insertBefore(span, node.nextSibling);
        next = span;
      }
      if (next === node) range.setStartAfter(node);
      else range.setStartAfter(next);
      range.collapse(true);
      sel.removeAllRanges();
      sel.addRange(range);
    }
    props.onTextChange(serializeEditor(editor));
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

  const placeCaretAtEnd = (el: HTMLDivElement) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    range.collapse(false);
    const sel = window.getSelection();
    if (sel) {
      sel.removeAllRanges();
      sel.addRange(range);
    }
  };

  onMount(() => {
    rebuild();
    document.addEventListener("selectionchange", reportSelection);
    onCleanup(() => document.removeEventListener("selectionchange", reportSelection));
    if (props.editable && editor) {
      editor.focus();
      placeCaretAtEnd(editor);
      // The sheet's focus trap runs in a microtask after ours; keep the caret
      // at the end of the editable text instead of the start.
      queueMicrotask(() => {
        if (props.editable && editor && document.activeElement === editor) placeCaretAtEnd(editor);
      });
    }
  });

  const onBeforeInput = (e: InputEvent) => {
    if (!props.editable) e.preventDefault();
  };

  const onPaste = (e: ClipboardEvent) => {
    e.preventDefault();
    if (!props.editable) return;
    const text = e.clipboardData?.getData("text/plain") ?? "";
    if (text) insertAtSelection(text);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!props.editable) return;
    if (e.key === "Enter" && !e.metaKey && !e.ctrlKey && !e.altKey && !e.isComposing) {
      e.preventDefault();
      e.stopPropagation();
      insertAtSelection("\n");
    }
  };

  const onCompositionEnd = () => {
    if (!props.editable) rebuild();
    else syncText();
  };

  return (
    <div
      ref={editor}
      class={`${s.box} ${props.editable ? s.editable : ""} ${props.syntax === "plain" ? "" : s.mono}`}
      contentEditable={props.editable ? "plaintext-only" : true}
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
      onCompositionEnd={onCompositionEnd}
    />
  );
}
