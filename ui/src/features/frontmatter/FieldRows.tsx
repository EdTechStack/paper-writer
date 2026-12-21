import { createEffect, createSignal, For, Match, on, onMount, Show, Switch } from "solid-js";
import { Dynamic } from "solid-js/web";
import { Popover } from "~/components/Popover";
import { fadeTo } from "~/design/motion";
import type { FormField } from "~/ipc/client";
import { now } from "~/shell/stores";
import { t } from "~/i18n";
import type { FormContext } from "./context";
import { DatePicker } from "./DatePicker";
import { fieldIcon } from "./icons";
import { fileName, formatDate, textValue, toIsoDate, valueText } from "./model";
import { RowSelect } from "./RowSelect";
import s from "./FieldRows.module.css";

/** TITLE PAGE section: one row per template `[[fields]]` entry. */
export function TitlePageSection(props: { ctx: FormContext }) {
  const keys = () => props.ctx.store.form()?.fields.map((f) => f.key) ?? [];
  return (
    <section class={s.section} aria-labelledby="fm-title-page">
      <div class={s.sectionHeader}>
        <h2 id="fm-title-page" class={s.eyebrow}>
          {t("frontmatter.titlePage")}
        </h2>
      </div>
      {/* Keyed by field key: a patched field object never re-creates its row (focus, caret survive). */}
      <For each={keys()}>
        {(key) => {
          const field = () => props.ctx.store.form()?.fields.find((f) => f.key === key);
          return (
            <Show when={field()}>
              <FieldRow ctx={props.ctx} field={field()!} />
            </Show>
          );
        }}
      </For>
    </section>
  );
}

/** Label column (icon 16 + label 13 muted, 120 px) shared by every 04A value row. */
export function RowLabel(props: { icon: string; label: string; id?: string; tall?: boolean }) {
  return (
    <div class={s.label} classList={{ [s.labelTall!]: props.tall }}>
      <Dynamic component={fieldIcon(props.icon)} class={s.icon} />
      <span id={props.id} class={s.labelText}>
        {props.label}
      </span>
    </div>
  );
}

function FieldRow(props: { ctx: FormContext; field: FormField }) {
  let row!: HTMLDivElement;
  const id = () => `fm-field-${props.field.key}`;
  const frozen = () => props.ctx.store.frozen();
  const focus = () => props.ctx.onFocusField(props.field.key);
  const blur = () => {
    props.ctx.onFocusField(null);
    void props.ctx.store.flush(props.field.key);
  };
  const register = (el: HTMLElement) => props.ctx.registerField(props.field.key, el);

  // Click on the page → flash the row background (accent soft, fading).
  createEffect(
    on(
      () => props.ctx.flashKey() === props.field.key,
      (flashing) => {
        if (!flashing) return;
        fadeTo(row, { backgroundColor: ["#EAF0FD", "#EAF0FD00"] }, "base");
        // A 200 ms ease is too quick to notice after a jump; hold, then fade.
        setTimeout(() => fadeTo(row, { backgroundColor: "#EAF0FD00" }, "base"), 600);
      },
      { defer: true },
    ),
  );

  return (
    <div
      ref={row}
      class={s.row}
      classList={{ [s.rowMultiline!]: props.field.multiline }}
      data-field={props.field.key}
    >
      <RowLabel icon={props.field.icon} label={props.field.label} id={`${id()}-label`} tall={props.field.multiline} />
      <Show
        when={props.ctx.store.form()?.latex && props.field.value.kind === "raw"}
        fallback={
          <Switch>
            <Match when={props.field.kind === "text" || props.field.kind === "email"}>
              <TextValue ctx={props.ctx} field={props.field} labelId={`${id()}-label`} onFocus={focus} onBlur={blur} ref={register} />
            </Match>
            <Match when={props.field.kind === "select"}>
              <RowSelect
                label={props.field.label}
                value={valueText(props.field.value) || <span class={s.placeholder}>{props.field.placeholder ?? t("frontmatter.choose")}</span>}
                disabled={frozen()}
                items={props.field.options.map((o) => ({ id: o, label: o, checked: o === valueText(props.field.value) }))}
                onSelect={(o) => void props.ctx.store.setField(props.field.key, { kind: "text", value: o })}
                onFocus={focus}
                onBlur={() => props.ctx.onFocusField(null)}
                ref={register}
              />
            </Match>
            <Match when={props.field.kind === "date"}>
              <DateValue ctx={props.ctx} field={props.field} onFocus={focus} onBlur={() => props.ctx.onFocusField(null)} ref={register} />
            </Match>
            <Match when={props.field.kind === "image"}>
              <LogoValue ctx={props.ctx} field={props.field} ref={register} onFocus={focus} onBlur={() => props.ctx.onFocusField(null)} />
            </Match>
            <Match when={props.field.kind === "fixed"}>
              <div class={s.fixed} tabIndex={0} ref={(el) => register(el)} title={t("frontmatter.setByTemplate")} onFocus={focus} onBlur={() => props.ctx.onFocusField(null)}>
                <FixedText field={props.field} />
              </div>
            </Match>
          </Switch>
        }
      >
        <SourceValue ctx={props.ctx} field={props.field} ref={register} />
      </Show>
    </div>
  );
}

function FixedText(props: { field: FormField }) {
  return (
    <Show when={props.field.value.kind === "raw"} fallback={<span class={s.value}>{valueText(props.field.value)}</span>}>
      <code class={s.raw}>{valueText(props.field.value)}</code>
    </Show>
  );
}

/** LaTeX value containing other macros: shown as code, edited in the source file. */
function SourceValue(props: { ctx: FormContext; field: FormField; ref: (el: HTMLElement) => void }) {
  const source = () => (props.field.value.kind === "raw" ? props.field.value.source : "");
  return (
    <div class={s.source}>
      <code ref={props.ref} class={s.raw} tabIndex={0} title={t("frontmatter.setByTemplate")}>
        {source()}
      </code>
      <button type="button" class={s.link} onClick={() => props.ctx.openSource(props.field.from)}>
        {t("frontmatter.editInSource")}
      </button>
    </div>
  );
}

/** Plain text until focused; then the outlined accent field (11B/04A). Writes on input (debounced). */
function TextValue(props: {
  ctx: FormContext;
  field: FormField;
  labelId: string;
  onFocus: () => void;
  onBlur: () => void;
  ref: (el: HTMLElement) => void;
}) {
  const raw = () => props.field.value.kind === "raw";
  // While the field has focus it shows exactly what was typed: a saved value may come
  // back normalized (TeX drops a trailing space) and must not move the caret mid-typing.
  const [draft, setDraft] = createSignal<string | null>(null);
  const text = () => draft() ?? valueText(props.field.value);
  const placeholder = () => props.field.placeholder ?? (props.field.optional ? t("frontmatter.optional") : props.field.value.kind === "auto" ? t("frontmatter.templateDefault") : "");
  const write = (v: string) => {
    setDraft(v);
    props.ctx.store.input(props.field.key, textValue(props.field, v));
  };
  const blur = () => {
    setDraft(null);
    props.onBlur();
  };
  const disabled = () => props.ctx.store.frozen() || raw();

  return (
    <Show
      when={props.field.multiline}
      fallback={
        <input
          ref={props.ref}
          class={s.input}
          classList={{ [s.raw!]: raw() }}
          type={props.field.kind === "email" ? "email" : "text"}
          value={text()}
          placeholder={placeholder()}
          aria-labelledby={props.labelId}
          disabled={disabled()}
          spellcheck={false}
          autocomplete="off"
          onInput={(e) => write(e.currentTarget.value)}
          onFocus={() => props.onFocus()}
          onBlur={blur}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur();
          }}
        />
      }
    >
      <AutoTextarea
        ref={props.ref}
        value={text()}
        placeholder={placeholder()}
        labelId={props.labelId}
        disabled={disabled()}
        lineBreaks={valueText(props.field.value).includes("\n")}
        onInput={write}
        onFocus={props.onFocus}
        onBlur={blur}
      />
    </Show>
  );
}

/**
 * Multiline value: wraps, grows with its content, ↩ commits. A title is one paragraph
 * (line breaks become spaces); a value written on several lines (a LaTeX author with
 * its institute) keeps them, and ⇧↩ adds one.
 */
function AutoTextarea(props: {
  ref: (el: HTMLElement) => void;
  value: string;
  placeholder: string;
  labelId: string;
  disabled: boolean;
  lineBreaks?: boolean;
  onInput: (v: string) => void;
  onFocus: () => void;
  onBlur: () => void;
}) {
  let el!: HTMLTextAreaElement;
  const fit = () => {
    el.style.height = "0px";
    el.style.height = `${el.scrollHeight}px`;
  };
  onMount(() => {
    fit();
    // Fonts settle after first layout; refit once they're ready.
    void document.fonts?.ready.then(fit);
  });
  createEffect(on(() => props.value, () => queueMicrotask(fit), { defer: true }));
  return (
    <textarea
      ref={(t) => {
        el = t;
        props.ref(t);
      }}
      class={`${s.input} ${s.textarea}`}
      rows={1}
      value={props.value}
      placeholder={props.placeholder}
      aria-labelledby={props.labelId}
      disabled={props.disabled}
      spellcheck={true}
      onInput={(e) => {
        const v = e.currentTarget.value;
        props.onInput(props.lineBreaks ? v : v.replace(/\n/g, " "));
        fit();
      }}
      onFocus={() => props.onFocus()}
      onBlur={() => props.onBlur()}
      onKeyDown={(e) => {
        if (e.key === "Enter" && e.shiftKey && props.lineBreaks) return;
        if (e.key === "Enter" || e.key === "Escape") {
          e.preventDefault();
          e.currentTarget.blur();
        }
      }}
    />
  );
}

function DateValue(props: { ctx: FormContext; field: FormField; onFocus: () => void; onBlur: () => void; ref: (el: HTMLElement) => void }) {
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;
  const iso = () => valueText(props.field.value);
  const d = now();
  const today = toIsoDate(d.getFullYear(), d.getMonth(), d.getDate());
  return (
    <>
      <button
        ref={(el) => {
          trigger = el;
          props.ref(el);
        }}
        type="button"
        class={s.selectTrigger}
        aria-haspopup="dialog"
        aria-expanded={open()}
        aria-label={t("frontmatter.dateAria", { label: props.field.label, date: iso() ? formatDate(iso()) : t("frontmatter.dateNotSet") })}
        disabled={props.ctx.store.frozen()}
        onClick={() => setOpen((o) => !o)}
        onFocus={() => props.onFocus()}
        onBlur={() => !open() && props.onBlur()}
      >
        <span class={s.value}>{iso() ? formatDate(iso()) : <span class={s.placeholder}>{t("frontmatter.chooseDate")}</span>}</span>
      </button>
      <Popover
        open={open()}
        onClose={() => {
          setOpen(false);
          props.onBlur();
        }}
        anchor={trigger}
        placement="bottom-start"
        material="glass"
        role="dialog"
        label={`${props.field.label} date`}
        autoFocus
      >
        <DatePicker
          value={iso()}
          today={today}
          onPick={(v) => {
            setOpen(false);
            void props.ctx.store.setField(props.field.key, { kind: "date", value: v });
            trigger.focus();
          }}
        />
      </Popover>
    </>
  );
}

const LOGO_EXTENSIONS = ["svg", "png", "pdf"];

/** Native file dialog (`@tauri-apps/plugin-dialog`); `null` = cancelled or unavailable. */
async function pickLogo(): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ multiple: false, directory: false, filters: [{ name: t("frontmatter.logo"), extensions: LOGO_EXTENSIONS }] });
    return typeof r === "string" ? r : null;
  } catch {
    return null;
  }
}

function LogoValue(props: { ctx: FormContext; field: FormField; ref: (el: HTMLElement) => void; onFocus: () => void; onBlur: () => void }) {
  const path = () => (props.field.value.kind === "image" ? props.field.value.path : "");
  const [busy, setBusy] = createSignal(false);
  const replace = async () => {
    const src = await pickLogo();
    if (!src) return;
    setBusy(true);
    await props.ctx.store.setLogo(src);
    setBusy(false);
  };
  return (
    <div class={s.logo}>
      <span class={s.thumb} aria-hidden="true" />
      <span class={s.logoName} title={path()}>
        <Show when={path()} fallback={<span class={s.placeholder}>{t("frontmatter.templateDefault")}</span>}>
          {fileName(path())}
        </Show>
      </span>
      <button
        ref={props.ref}
        type="button"
        class={s.link}
        disabled={props.ctx.store.frozen() || busy()}
        aria-label={t("frontmatter.replaceAria", { label: props.field.label.toLowerCase() })}
        onClick={() => void replace()}
        onFocus={() => props.onFocus()}
        onBlur={() => props.onBlur()}
      >
        {t("frontmatter.replace")}
      </button>
    </div>
  );
}

/** Rows that render code (`raw` values) are not editable in the form. */
export function isEditable(f: FormField): boolean {
  return f.kind !== "fixed" && f.value.kind !== "raw";
}

