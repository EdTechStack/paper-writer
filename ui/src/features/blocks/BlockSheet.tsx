/**
 * 19B Write — Save as Block / Edit Block sheet.
 *
 * Opened through the shell's overlay registry: `registerOverlay("block-sheet",
 * BlockSheetHost)` and the seam `registerBlockSheet` from `./seams` (both the
 * document bar's Save Selection and the block menu's Edit call
 * `openBlockSheet`). The sheet saves a selected paragraph or edits a block,
 * shows fields as chips and never shows the `⟦ ⟧` markers: the Rust rule
 * (`blocks_text_markers`) says what is a field.
 */
import { batch, createEffect, createSignal, on, onCleanup, onMount, Show, untrack, type JSX } from "solid-js";
import { Button, Eyebrow, Sheet, toast, Toggle } from "~/components";
import { createId } from "~/components/lib/overlay";
import { t, tn } from "~/i18n";
import {
  call,
  commands,
  type Block,
  type BlockCheck,
  type BlockMarker,
  type BlockNeeds,
  type BlockSaveOutcome,
  type BlockSaveRequest,
  type BlockSyntax,
} from "~/ipc/client";
import { manuscriptApi } from "~/features/write/manuscriptApi";
import { registerOverlay } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { projectById } from "~/shell/stores";
import {
  renameMarkers,
  replaceMarkerOccurrence,
  TextArea,
  wrapSelection,
  type DraftField,
  type TextSelection,
} from "./fields";
import { registerBlockSheet, type BlockSheetRequest } from "./seams";
import s from "./BlockSheet.module.css";

/** Dev-only state seeds for the deep links (`BlockSheetScreens.ts`). */
export type BlockSheetSeed = {
  /** Open the "Name the field" popover for literal words in the draft. */
  openNewField?: { from: number; to: number; name: string; startOn: boolean };
  /** Start with the "name already used" footer (19B-exists). */
  nameTaken?: boolean;
  /** Blue selection over literal words (19B-field). */
  highlight?: TextSelection;
};

const [seed, setSeed] = createSignal<BlockSheetSeed | null>(null);
/** Set before `openBlockSheet`; read once when the sheet body mounts. */
export function seedBlockSheet(next: BlockSheetSeed | null) {
  setSeed(next);
}

type FieldPopover =
  | {
      kind: "new";
      from: number;
      to: number;
      name: string;
      startOn: boolean;
      startingText: string;
      error: string | null;
    }
  | {
      kind: "edit";
      marker: { from: number; to: number; name: string };
      name: string;
      startOn: boolean;
      startingText: string;
      error: string | null;
    };

/** 19B sheet host (always mounted via `registerOverlay("block-sheet")`). */
export function BlockSheetHost(): JSX.Element {
  const [request, setRequest] = createSignal<BlockSheetRequest | null>(null);
  let confirmAction: (() => void) | undefined;

  onMount(() => {
    const unregister = registerBlockSheet((req) => {
      confirmAction = undefined;
      setRequest(req);
    });
    onCleanup(unregister);
  });

  const close = () => {
    seedBlockSheet(null);
    confirmAction = undefined;
    setRequest(null);
  };

  const cut = () => {
    const r = request();
    return r?.mode === "new" && !r.check.complete;
  };

  return (
    <Sheet
      open={!!request()}
      onClose={close}
      onConfirm={() => confirmAction?.()}
      width={cut() ? 440 : 560}
      top="180px"
      label={request()?.mode === "edit" ? t("blocks.sheet.editTitle") : t("blocks.sheet.title")}
      class={cut() ? s.cutSheet : s.sheet}
    >
      <Show when={request()} keyed>
        {(req) => (
          <BlockSheetBody
            req={req}
            onClose={close}
            onReplace={(next) => setRequest(next)}
            registerConfirm={(fn) => {
              confirmAction = fn;
            }}
          />
        )}
      </Show>
    </Sheet>
  );
}

registerOverlay("block-sheet", BlockSheetHost);

type BodyProps = {
  req: BlockSheetRequest;
  onClose: () => void;
  onReplace: (req: BlockSheetRequest) => void;
  registerConfirm: (fn: (() => void) | undefined) => void;
};

function BlockSheetBody(props: BodyProps): JSX.Element {
  if (props.req.mode === "new" && !props.req.check.complete) {
    return <CutBody req={props.req} onClose={props.onClose} onReplace={props.onReplace} registerConfirm={props.registerConfirm} />;
  }
  return <MainBody req={props.req} onClose={props.onClose} registerConfirm={props.registerConfirm} />;
}

/** Maximum characters of the cut-selection preview (one line, with "…"). */
export const CUT_PREVIEW_MAX = 48;

/** What the writer selected, on one line; too long is cut with "…" at the end. */
export function cutPreview(text: string, max = CUT_PREVIEW_MAX): string {
  const one = text.replace(/\s+/g, " ").trim();
  const chars = Array.from(one);
  if (chars.length <= max) return one;
  return `${chars.slice(0, max).join("").trimEnd()}…`;
}

/** Short language tag a new block is saved with (a project can be `en+de`). */
export function blockLanguage(raw: string): string {
  const first = raw.trim().split("+")[0]?.trim();
  return first || "en";
}

// ── Selection cuts a command / bracket / environment in half ─────────────────

function CutBody(props: {
  req: Extract<BlockSheetRequest, { mode: "new" }>;
  onClose: () => void;
  onReplace: (req: BlockSheetRequest) => void;
  registerConfirm: (fn: (() => void) | undefined) => void;
}) {
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const extend = async () => {
    if (busy()) return;
    setBusy(true);
    setError(null);
    const check = props.req.check;
    const r = await call(
      commands.blocksCheck({
        project_id: props.req.projectId,
        file: props.req.file,
        from: check.range.from,
        to: check.range.to,
      }),
    );
    setBusy(false);
    if (!r.ok) {
      setError(r.error.message || t("blocks.cut.recheckFailed"));
      return;
    }
    // Put the extended range into the editor, where the writer can see it.
    const api = manuscriptApi();
    const view = api && api.projectId === props.req.projectId ? api.view() : undefined;
    if (view) {
      view.dispatch({
        selection: { anchor: r.data.range.from, head: r.data.range.to },
        scrollIntoView: true,
      });
      view.focus();
    }
    props.onReplace({ ...props.req, check: r.data });
  };

  onMount(() => props.registerConfirm(() => void extend()));
  onCleanup(() => props.registerConfirm(undefined));
  useScreenReady(() => true);

  const shownText = () => {
    const explicit = props.req.selectedText;
    if (explicit && explicit.trim()) return cutPreview(explicit);
    const api = manuscriptApi();
    const view = api && api.projectId === props.req.projectId ? api.view() : undefined;
    const main = view?.state?.selection?.main;
    if (view?.state && main && main.from !== main.to) {
      const text = view.state.sliceDoc(main.from, main.to);
      if (text.trim()) return cutPreview(text);
    }
    return cutPreview(props.req.check.text);
  };

  return (
    <div class={s.cutBody}>
      <div class={s.cutText} data-cut-text>
        {shownText()}
      </div>
      <div class={s.cutWarn}>
        <span class={s.dot} aria-hidden="true" />
        <span>{t("blocks.cut.warning")}</span>
      </div>
      <Show when={error()}>
        {(message) => (
          <div class={s.saveError} role="alert">
            {message()}
          </div>
        )}
      </Show>
      <div class={s.cutActions}>
        <Button variant="secondary" size={30} onClick={props.onClose}>
          {t("blocks.button.cancel")}
        </Button>
        <Button variant="primary" size={30} loading={busy()} onClick={() => void extend()}>
          {t("blocks.button.extendSelection")}
        </Button>
      </div>
    </div>
  );
}

// ── Save as Block / Edit Block ──────────────────────────────────────────────

function MainBody(props: {
  req: BlockSheetRequest;
  onClose: () => void;
  registerConfirm: (fn: (() => void) | undefined) => void;
}) {
  const isEdit = props.req.mode === "edit";
  const editBlock = isEdit ? (props.req as Extract<BlockSheetRequest, { mode: "edit" }>).block : null;
  const newReq = !isEdit ? (props.req as Extract<BlockSheetRequest, { mode: "new" }>) : null;
  const check: BlockCheck | null = newReq?.check ?? null;
  const block: Block | null = editBlock;
  const syntax: BlockSyntax = block ? block.syntax : check!.syntax;
  // A project can be `en+de`; show both languages, save a valid short tag.
  const language = () => (block ? block.language : (projectById(newReq!.projectId)?.language ?? newReq!.language));

  const init = untrack(() => {
    const sd = seed();
    if (sd) seedBlockSheet(null);
    return sd;
  });

  const initialName = block ? block.name : check!.suggested_name;
  const initialText = block ? block.text : check!.text;
  const initialFields: DraftField[] = block
    ? (block.fields ?? []).map((f) => ({ name: f.name, default: f.default ?? null }))
    : (check!.fields ?? []).map((f) => ({ name: f.name, default: f.default ?? null }));

  const [name, setName] = createSignal(initialName);
  const [text, setText] = createSignal(initialText);
  const [fields, setFields] = createSignal<DraftField[]>(initialFields);
  const [markers, setMarkers] = createSignal<BlockMarker[]>([]);
  const [revision, setRevision] = createSignal(0);
  const [ready, setReady] = createSignal(false);
  const [saving, setSaving] = createSignal(false);
  const [saveError, setSaveError] = createSignal<{ title: string; detail: string | null } | null>(null);
  const [clash, setClash] = createSignal(init?.nameTaken ?? false);
  const [selection, setSelection] = createSignal<TextSelection | null>(null);
  const [selectionAllowed, setSelectionAllowed] = createSignal<boolean | null>(null);
  const [highlight, setHighlight] = createSignal<TextSelection | null>(init?.highlight ?? null);
  const [applying, setApplying] = createSignal(false);

  const seedField = init?.openNewField;
  const [popover, setPopover] = createSignal<FieldPopover | null>(
    seedField
      ? {
          kind: "new",
          from: seedField.from,
          to: seedField.to,
          name: seedField.name,
          startOn: seedField.startOn,
          startingText: initialText.slice(seedField.from, seedField.to),
          error: null,
        }
      : null,
  );

  const titleId = createId("block-title");
  const nameId = createId("block-name");
  const fieldNameId = createId("block-field-name");
  const fieldDefaultId = createId("block-field-default");
  const startLabelId = createId("block-field-start");

  let nameInput: HTMLInputElement | undefined;
  let fieldNameInput: HTMLInputElement | undefined;
  let probeSeq = 0;

  useScreenReady(() => ready());

  onMount(() => {
    void call(commands.blocksTextMarkers(syntax, initialText)).then((r) => {
      if (r.ok) setMarkers(r.data);
      setReady(true);
      setRevision((v) => v + 1);
    });
    props.registerConfirm(() => {
      if (applying()) return;
      if (popover()) {
        void applyPopover();
        return;
      }
      if (!clash() && !saving()) void save();
    });
    if (!popover()) {
      if (isEdit) {
        // The text area focuses itself once it mounts (Edit Block frame).
      } else {
        queueMicrotask(() => {
          nameInput?.focus();
          nameInput?.select();
        });
      }
    }
  });
  onCleanup(() => props.registerConfirm(undefined));

  // Focus the Field name input whenever the popover opens or changes kind.
  createEffect(
    on(
      () => popover()?.kind,
      (kind) => {
        if (!kind) return;
        queueMicrotask(() => {
          if (!fieldNameInput) return;
          fieldNameInput.focus();
          const end = fieldNameInput.value.length;
          fieldNameInput.setSelectionRange(end, end);
        });
      },
      { defer: true },
    ),
  );
  onMount(() => {
    if (popover()) {
      queueMicrotask(() => {
        if (!fieldNameInput) return;
        fieldNameInput.focus();
        const end = fieldNameInput.value.length;
        fieldNameInput.setSelectionRange(end, end);
      });
    }
  });

  // Esc closes the field popover before the sheet (capture runs before Sheet's listener).
  onMount(() => {
    const onDocKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !popover()) return;
      e.preventDefault();
      e.stopPropagation();
      closePopover();
    };
    document.addEventListener("keydown", onDocKey, true);
    onCleanup(() => document.removeEventListener("keydown", onDocKey, true));
  });

  const handleClose = () => props.onClose();

  const handleSelection = (sel: TextSelection | null) => {
    if (popover()) return;
    setSelection(sel);
    setSelectionAllowed(null);
    const seq = ++probeSeq;
    if (!sel) return;
    const probe = wrapSelection(text(), sel.from, sel.to, "Field");
    void call(commands.blocksTextMarkers(syntax, probe.text)).then((r) => {
      if (seq !== probeSeq) return;
      if (!r.ok) {
        setSelectionAllowed(false);
        return;
      }
      const ok = r.data.some((m) => m.name === "Field" && m.from === probe.from && m.to === probe.to);
      setSelectionAllowed(ok);
    });
  };

  const openNewField = (sel: TextSelection) => {
    probeSeq += 1;
    setSelection(null);
    setSelectionAllowed(null);
    setHighlight(null);
    setPopover({
      kind: "new",
      from: sel.from,
      to: sel.to,
      name: "",
      startOn: false,
      startingText: text().slice(sel.from, sel.to),
      error: null,
    });
  };

  const openChip = (at: { from: number; to: number; name: string }) => {
    probeSeq += 1;
    setSelection(null);
    setSelectionAllowed(null);
    setHighlight(null);
    const def = fields().find((f) => f.name === at.name);
    setPopover({
      kind: "edit",
      marker: { from: at.from, to: at.to, name: at.name },
      name: at.name,
      startOn: !!def?.default,
      startingText: def?.default ?? "",
      error: null,
    });
  };

  const closePopover = () => {
    setPopover(null);
    setHighlight(null);
    setSelection(null);
  };

  const patchPopover = (patch: Partial<{ name: string; startOn: boolean; startingText: string; error: string | null }>) => {
    setPopover((p) => (p ? { ...p, ...patch } : p));
  };

  const fieldDefault = (f: DraftField) => (f.default && f.default.trim() ? f.default : null);

  const applyNew = async (p: Extract<FieldPopover, { kind: "new" }>) => {
    const trimmed = p.name.trim();
    if (!trimmed) {
      patchPopover({ error: t("blocks.field.nameMissing") });
      return;
    }
    setApplying(true);
    const wrapped = wrapSelection(text(), p.from, p.to, trimmed);
    const r = await call(commands.blocksTextMarkers(syntax, wrapped.text));
    setApplying(false);
    if (!r.ok) {
      patchPopover({ error: r.error.message });
      return;
    }
    const found = r.data.some((m) => m.name === trimmed && m.from === wrapped.from && m.to === wrapped.to);
    if (!found) {
      patchPopover({ error: t("blocks.field.nameInvalid") });
      return;
    }
    let nextFields = fields();
    if (!nextFields.some((f) => f.name === trimmed)) {
      nextFields = [...nextFields, { name: trimmed, default: p.startOn ? p.startingText : null }];
    }
    batch(() => {
      setText(wrapped.text);
      setFields(nextFields);
      setMarkers(r.data);
      setRevision((v) => v + 1);
      setPopover(null);
      setHighlight(null);
      setSelection(null);
    });
  };

  const applyEdit = async (p: Extract<FieldPopover, { kind: "edit" }>) => {
    const oldName = p.marker.name;
    const newName = p.name.trim();
    if (!newName) {
      patchPopover({ error: t("blocks.field.nameMissing") });
      return;
    }
    setApplying(true);
    const cur = text();
    if (newName === oldName) {
      setApplying(false);
      const def = p.startOn ? (p.startingText.trim() ? p.startingText : null) : null;
      setFields((list) => list.map((f) => (f.name === oldName ? { name: f.name, default: def } : f)));
      closePopover();
      return;
    }
    const fresh = await call(commands.blocksTextMarkers(syntax, cur));
    if (!fresh.ok) {
      setApplying(false);
      patchPopover({ error: fresh.error.message });
      return;
    }
    const nextText = renameMarkers(cur, fresh.data, oldName, newName);
    const r = await call(commands.blocksTextMarkers(syntax, nextText));
    setApplying(false);
    const renamedOk =
      r.ok &&
      r.data.length === fresh.data.length &&
      !r.data.some((m) => m.name === oldName) &&
      r.data.some((m) => m.name === newName);
    if (!r.ok || !renamedOk) {
      patchPopover({ error: r.ok ? t("blocks.field.nameInvalid") : r.error.message });
      return;
    }
    const def = p.startOn ? (p.startingText.trim() ? p.startingText : null) : null;
    const targetExists = fields().some((f) => f.name === newName);
    const nextFields = targetExists
      ? fields().filter((f) => f.name !== oldName)
      : fields().map((f) => (f.name === oldName ? { name: newName, default: def } : f));
    batch(() => {
      setText(nextText);
      setFields(nextFields);
      setMarkers(r.data);
      setRevision((v) => v + 1);
      setPopover(null);
      setHighlight(null);
      setSelection(null);
    });
  };

  const turnIntoWords = async (p: Extract<FieldPopover, { kind: "edit" }>) => {
    const oldName = p.marker.name;
    const replacement = p.startingText.trim() ? p.startingText : oldName;
    const nextText = replaceMarkerOccurrence(text(), p.marker, replacement);
    setApplying(true);
    const r = await call(commands.blocksTextMarkers(syntax, nextText));
    setApplying(false);
    if (!r.ok) {
      patchPopover({ error: r.error.message });
      return;
    }
    const stillUsed = r.data.some((m) => m.name === oldName);
    const usingDef = p.startOn ? (p.startingText.trim() ? p.startingText : null) : null;
    const nextFields = stillUsed
      ? fields().map((f) => (f.name === oldName ? { name: f.name, default: usingDef } : f))
      : fields().filter((f) => f.name !== oldName);
    batch(() => {
      setText(nextText);
      setFields(nextFields);
      setMarkers(r.data);
      setRevision((v) => v + 1);
      setPopover(null);
      setHighlight(null);
      setSelection(null);
    });
  };

  const applyPopover = async () => {
    const p = popover();
    if (!p || applying()) return;
    if (p.kind === "new") await applyNew(p);
    else await applyEdit(p);
  };

  let lastClashName = initialName.trim();
  const save = async (clashChoice?: "replace" | "keep-both") => {
    if (saving()) return;
    const trimmed = name().trim();
    if (!trimmed) return;
    setSaveError(null);
    setSaving(true);
    const draft = {
      name: trimmed,
      syntax,
      language: block ? block.language : blockLanguage(language()),
      text: text(),
      fields: fields().map((f) => ({ name: f.name, default: fieldDefault(f) })),
    };
    const req: BlockSaveRequest = {
      draft,
      id: block ? block.id : null,
      on_clash: clashChoice ?? null,
    };
    const r = await call(commands.blocksSave(req));
    setSaving(false);
    if (!r.ok) {
      setSaveError({ title: t("blocks.sheet.saveError"), detail: r.error.message });
      return;
    }
    const outcome: BlockSaveOutcome = r.data;
    if (outcome.kind === "name-taken") {
      lastClashName = trimmed;
      setClash(true);
      return;
    }
    toast.show({ title: t("blocks.toast.saved"), meta: outcome.block.name, tone: "success" });
    handleClose();
  };

  const onBodyKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Enter" || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const target = e.target as HTMLElement | null;
    if (!target) return;
    if (target.closest("[data-field-popover]") || target.closest("button")) return;
    if (isEdit && target.closest("[data-block-text]")) return;
    if (clash()) return;
    e.preventDefault();
    void save();
  };

  const onTextChange = (next: string) => {
    setText(next);
    if (saveError()) setSaveError(null);
  };

  const languageLabel = (tag: string) => {
    const parts = tag
      .trim()
      .toLowerCase()
      .split("+")
      .map((p) => p.trim())
      .filter(Boolean);
    if (parts.length > 1) {
      const hasEn = parts.some((p) => p === "en" || p.startsWith("en-") || p.startsWith("en_"));
      const hasDe = parts.some((p) => p === "de" || p.startsWith("de-") || p.startsWith("de_"));
      if (hasEn && hasDe) return t("blocks.language.enDe");
    }
    const low = tag.trim().toLowerCase();
    if (low === "en" || low.startsWith("en-") || low.startsWith("en_")) return t("blocks.language.en");
    if (low === "de" || low.startsWith("de-") || low.startsWith("de_")) return t("blocks.language.de");
    return tag;
  };

  const syntaxLabel = () => {
    if (syntax === "plain") return t("blocks.syntax.plain");
    if (syntax === "typst") return t("blocks.syntax.typst");
    return t("blocks.syntax.latex");
  };

  const quietLine = () => {
    if (isEdit) return t("blocks.sheet.editQuiet");
    return needsLine(check!.needs);
  };

  const selected = () => selection();

  return (
    <div class={s.body} onKeyDown={onBodyKeyDown}>
      <header class={s.header}>
        <Eyebrow variant="sheet" as="h2" id={titleId} class={s.eyebrow}>
          {isEdit ? t("blocks.sheet.editTitle") : t("blocks.sheet.title")}
        </Eyebrow>
        <Show when={!isEdit}>
          <div class={s.where}>{t("blocks.sheet.where")}</div>
        </Show>
      </header>

      <div class={s.field}>
        <label class={s.label} for={nameId}>
          {t("blocks.sheet.name")}
        </label>
        <div class={s.nameBox}>
          <input
            ref={nameInput}
            id={nameId}
            class={s.nameInput}
            value={name()}
            spellcheck={false}
            autocomplete="off"
            onInput={(e) => {
              setName(e.currentTarget.value);
              if (clash()) setClash(false);
              if (saveError()) setSaveError(null);
            }}
          />
        </div>
      </div>

      <div class={s.textField}>
        <div class={s.textHead}>
          <span class={s.label}>{t("blocks.sheet.text")}</span>
          <span class={s.kind}>{t("blocks.sheet.kind", { syntax: syntaxLabel(), language: languageLabel(language()) })}</span>
        </div>
        <Show when={ready()} fallback={<div class={s.textLoading} aria-hidden="true" />}>
          <TextArea
            text={text()}
            markers={markers()}
            syntax={syntax}
            editable={isEdit}
            revision={revision()}
            highlight={highlight()}
            ariaLabel={isEdit ? t("blocks.sheet.textEditAria") : t("blocks.sheet.textAria")}
            ariaReadonly={!isEdit}
            onTextChange={onTextChange}
            onSelectionChange={handleSelection}
            onChipClick={openChip}
          />
        </Show>

        <Show when={!popover()}>
          <Show
            when={selected()}
            fallback={
              <Show when={!isEdit}>
                <div class={s.hint}>{t("blocks.sheet.textHint")}</div>
              </Show>
            }
          >
            {(sel) => (
              <div class={s.fieldRow}>
                <Button
                  variant="secondary"
                  size={30}
                  class={s.makeFieldBtn}
                  disabled={selectionAllowed() !== true}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => openNewField(sel())}
                >
                  {t("blocks.button.makeThisField")}
                </Button>
                <Show when={selectionAllowed() === false}>
                  <span class={s.fieldNote} role="status">
                    {t("blocks.field.notAllowed")}
                  </span>
                </Show>
              </div>
            )}
          </Show>
        </Show>

        <Show when={popover()}>
          {(p) => (
            <div class={s.popover} data-field-popover role="dialog" aria-label={t("blocks.field.popoverLabel")}>
              <div class={s.fieldLabel}>
                <label for={fieldNameId}>{t("blocks.field.nameLabel")}</label>
                <input
                  ref={fieldNameInput}
                  id={fieldNameId}
                  class={s.popoverInput}
                  value={p().name}
                  spellcheck={false}
                  autocomplete="off"
                  onInput={(e) => patchPopover({ name: e.currentTarget.value, error: null })}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.metaKey && !e.ctrlKey) {
                      e.preventDefault();
                      e.stopPropagation();
                      void applyPopover();
                    }
                  }}
                />
              </div>
              <div class={s.toggleRow}>
                <div class={s.toggleText}>
                  <div class={s.toggleTitle} id={startLabelId}>
                    {t("blocks.field.startWith")}
                  </div>
                  <div class={s.toggleSub}>
                    {p().startOn
                      ? t("blocks.field.startOn", { text: p().startingText.trim() || "…" })
                      : t("blocks.field.startOff")}
                  </div>
                </div>
                <Toggle
                  size="sm"
                  checked={p().startOn}
                  labelledBy={startLabelId}
                  onChange={(on) => patchPopover({ startOn: on, error: null })}
                />
              </div>
              <Show when={p().kind === "edit" && p().startOn}>
                <div class={s.fieldLabel}>
                  <label for={fieldDefaultId}>{t("blocks.field.startingText")}</label>
                  <input
                    id={fieldDefaultId}
                    class={s.popoverInput}
                    value={p().startingText}
                    spellcheck={false}
                    autocomplete="off"
                    onInput={(e) => patchPopover({ startingText: e.currentTarget.value, error: null })}
                  />
                </div>
              </Show>
              <Show when={p().error}>
                {(message) => (
                  <div class={s.fieldError} role="alert">
                    {message()}
                  </div>
                )}
              </Show>
              <div class={s.popoverActions}>
                <Show when={p().kind === "edit"}>
                  <button type="button" class={s.turnBack} onClick={() => void turnIntoWords(p() as Extract<FieldPopover, { kind: "edit" }>)}>
                    {t("blocks.button.turnIntoWords")}
                  </button>
                </Show>
                <div class={s.popoverButtons}>
                  <Button variant="secondary" size={30} onClick={closePopover}>
                    {t("blocks.button.cancel")}
                  </Button>
                  <Button variant="primary" size={30} loading={applying()} onClick={() => void applyPopover()}>
                    {p().kind === "new" ? t("blocks.button.makeField") : t("blocks.button.saveField")}
                  </Button>
                </div>
              </div>
            </div>
          )}
        </Show>

        <Show when={saveError()}>
          {(err) => (
            <div class={s.saveError} role="alert">
              <span>{err().title}</span>
              <Show when={err().detail}>
                <span class={s.errorDetail}>{err().detail}</span>
              </Show>
            </div>
          )}
        </Show>
      </div>

      <Show
        when={clash()}
        fallback={
          <footer class={s.footer}>
            <div class={s.quiet}>{quietLine()}</div>
            <Button variant="secondary" size={30} onClick={handleClose}>
              {t("blocks.button.cancel")}
            </Button>
            <Button variant="primary" size={30} disabled={!name().trim()} loading={saving()} onClick={() => void save()}>
              {t("blocks.button.save")}
            </Button>
          </footer>
        }
      >
        <footer class={s.clash}>
          <div class={s.clashLine}>
            <span class={s.dot} aria-hidden="true" />
            <span>{t("blocks.sheet.nameTaken", { name: name().trim() || lastClashName })}</span>
          </div>
          <div class={s.clashActions}>
            <Button variant="secondary" size={30} onClick={handleClose}>
              {t("blocks.button.cancel")}
            </Button>
            <Button variant="secondary" size={30} disabled={saving()} onClick={() => void save("replace")}>
              {t("blocks.button.replace")}
            </Button>
            <Button variant="primary" size={30} loading={saving()} onClick={() => void save("keep-both")}>
              {t("blocks.button.keepBoth")}
            </Button>
          </div>
        </footer>
      </Show>
    </div>
  );
}

/** The quiet footer line for a new block: what the other project needs too. */
export function needsLine(needs: BlockNeeds): string {
  const parts: string[] = [];
  if (needs.citations.length) parts.push(tn("blocks.needs.citations", needs.citations.length));
  if (needs.images.length) parts.push(tn("blocks.needs.images", needs.images.length));
  if (needs.labels.length) parts.push(tn("blocks.needs.labels", needs.labels.length));
  if (needs.commands.length) parts.push(tn("blocks.needs.commands", needs.commands.length));
  return parts.length ? parts.join(" ") : t("blocks.needs.none");
}
