import { t } from "~/i18n";
/**
 * 08B Edit Entry sheet (Paper 10P5-0): Fields | BibTeX. Fields per entry type
 * (type + cite key, title, author chips, year + venue, pages + DOI, URL, rest),
 * health hints under fields ("● Missing pages · Fetch from Crossref"), client
 * validation, then `citations_entry_save` (Rust validates again; raw BibTeX is
 * parsed with biblatex). Saving writes the paper's TOML and refs.bib; a changed
 * cite key renames it in the manuscript too.
 */
import { batch, createEffect, createSignal, For, on, onMount, Show } from "solid-js";
import { Button, MenuPopover, SegmentedControl, Sheet, Spinner, toast } from "~/components";
import { cx } from "~/components/lib/overlay";
import { Close, PencilSmall, UpDownSmall } from "~/design/icons";
import { call, commands, type EntryForm } from "~/ipc/client";
import { KIND_LABEL } from "~/lib/format";
import { projectById } from "~/shell/stores";
import { primaryKey } from "~/lib/platform";
import { fetchFromCrossref } from "./fixes";
import {
  ENTRY_TYPES,
  entryTypeLabel,
  FIELD_PLACEHOLDER,
  fieldLabel,
  fieldLayout,
  joinAuthors,
  splitAuthors,
  validateEntry,
} from "./model";
import { bumpCitations } from "./store";
import s from "./EditEntrySheet.module.css";

type Tab = "fields" | "bibtex";
const AUTHOR_CHIPS = 3;

export function EditEntrySheet(props: { projectId: string; citekey: string; onClose: () => void }) {
  const [open, setOpen] = createSignal(true);
  const [form, setForm] = createSignal<EntryForm | null>(null);
  const [tab, setTab] = createSignal<Tab>("fields");
  const [type, setType] = createSignal("");
  const [key, setKey] = createSignal("");
  const [values, setValues] = createSignal<Record<string, string>>({});
  const [authors, setAuthors] = createSignal<string[]>([]);
  const [allAuthors, setAllAuthors] = createSignal(false);
  const [raw, setRaw] = createSignal("");
  const [rawDirty, setRawDirty] = createSignal(false);
  const [error, setError] = createSignal<{ field: string; message: string } | null>(null);
  const [saving, setSaving] = createSignal(false);
  const [fetching, setFetching] = createSignal(false);
  const [typeOpen, setTypeOpen] = createSignal(false);
  const [editKey, setEditKey] = createSignal(false);
  let typeBtn: HTMLButtonElement | undefined;
  let keyInput: HTMLInputElement | undefined;

  const load = async () => {
    const r = await call(commands.citationsEntryGet(props.projectId, props.citekey));
    if (!r.ok) {
      toast.show({ title: "Couldn't open the entry", meta: r.error.message, tone: "error" });
      close();
      return;
    }
    apply(r.data);
  };
  const apply = (f: EntryForm) =>
    batch(() => {
      setForm(f);
      setType(f.entry_type);
      setKey(f.citekey);
      const v: Record<string, string> = {};
      for (const x of f.fields) v[x.name] = x.value;
      setValues(v);
      setAuthors(splitAuthors(v.author ?? ""));
      setRaw(f.bibtex.trim());
      setRawDirty(false);
      setError(null);
    });
  onMount(() => void load());

  const close = () => setOpen(false);
  // Unmount after the exit animation (the sheet keeps itself mounted while exiting).
  createEffect(on(open, (o) => !o && setTimeout(props.onClose, 260), { defer: true }));

  const set = (name: string, value: string) => {
    setValues((v) => ({ ...v, [name]: value }));
    if (error()?.field === name) setError(null);
  };
  const fieldValues = () => ({ ...values(), author: joinAuthors(authors()) });
  /** Fields shown beyond the type's own: only those with a value (archiveprefix is implied by arXiv). */
  const present = () =>
    Object.entries(values())
      .filter(([n, v]) => n !== "author" && n !== "title" && n !== "archiveprefix" && (v.trim() || requiredSet().has(n)))
      .map(([n]) => n);
  const issueFor = (name: string) => form()?.fields.find((f) => f.name === name)?.issue ?? null;
  const requiredSet = () => new Set(form()?.fields.filter((f) => f.required).map((f) => f.name) ?? []);

  const save = async () => {
    if (saving()) return;
    let payload;
    if (tab() === "bibtex" && rawDirty()) {
      payload = { mode: "raw" as const, bibtex: raw() };
    } else {
      const v = fieldValues();
      const bad = validateEntry(key(), v);
      if (bad) {
        setError(bad);
        setTab("fields");
        return;
      }
      const fields: [string, string][] = Object.entries(v).map(([k, x]) => [k, x]);
      if (key() !== props.citekey) fields.push(["citekey", key()]);
      payload = { mode: "fields" as const, entry_type: type(), fields };
    }
    setSaving(true);
    const r = await call(commands.citationsEntrySave(props.projectId, props.citekey, payload));
    setSaving(false);
    if (!r.ok) {
      setError({ field: tab() === "bibtex" ? "bibtex" : "form", message: r.error.message });
      return;
    }
    bumpCitations(props.projectId);
    toast.show({
      title: "Entry saved",
      meta: r.data.citekey !== props.citekey ? `Renamed to @${r.data.citekey} in the manuscript` : "refs.bib updated",
    });
    close();
  };

  const crossref = async () => {
    setFetching(true);
    const ok = await fetchFromCrossref(props.projectId, props.citekey);
    setFetching(false);
    if (ok) await load();
  };

  // Switching tabs: Fields → BibTeX shows the current field values once saved; keep raw edits separate.
  createEffect(
    on(tab, (t) => {
      if (t === "bibtex" && !rawDirty()) setRaw(form()?.bibtex.trim() ?? "");
    }),
  );

  const library = () => {
    const p = projectById(props.projectId);
    return p ? `In ${KIND_LABEL[p.kind]} library` : "In this library";
  };

  return (
    <Sheet open={open()} onClose={close} onConfirm={() => void save()} width={680} top="12.9vh" label={t("research.editEntry")}>
      <div class={s.head}>
        <div class={s.eyebrow}>{t("research.editEntry")}</div>
        <div class={s.where}>{library()}</div>
      </div>
      <div class={s.titleBlock}>
        <div class={s.title}>{values().title || props.citekey}</div>
        <SegmentedControl
          variant="sheet"
          label={t("research.editAs")}
          value={tab()}
          onChange={setTab}
          options={[
            { value: "fields", label: "Fields" },
            { value: "bibtex", label: "BibTeX" },
          ]}
        />
      </div>
      <Show when={form()} fallback={<div class={s.loading}><Spinner size={18} /></div>}>
        <Show
          when={tab() === "fields"}
          fallback={
            <div class={s.rawWrap}>
              <textarea
                class={cx(s.raw, error()?.field === "bibtex" && s.rawError)}
                value={raw()}
                spellcheck={false}
                aria-label={t("research.bibTeX")}
                onInput={(e) => {
                  setRaw(e.currentTarget.value);
                  setRawDirty(true);
                  setError(null);
                }}
              />
              <Show when={error()?.field === "bibtex"}>
                <div class={s.error}>{error()!.message}</div>
              </Show>
            </div>
          }
        >
          <div class={s.fields}>
            <div class={s.pair}>
              <div class={s.field}>
                <div class={s.label}>{t("research.entryType")}</div>
                <button
                  ref={typeBtn}
                  type="button"
                  class={cx(s.box, s.select)}
                  aria-haspopup="menu"
                  aria-expanded={typeOpen()}
                  onClick={() => setTypeOpen((o) => !o)}
                >
                  <span class={s.value}>{entryTypeLabel(type())}</span>
                  <span class={s.mono}>@{type()}</span>
                  <UpDownSmall size={10} class={s.chevrons} />
                </button>
                <MenuPopover
                  open={typeOpen()}
                  onClose={() => setTypeOpen(false)}
                  anchor={() => typeBtn ?? null}
                  placement="bottom-start"
                  width={260}
                  label={t("research.entryType")}
                  items={ENTRY_TYPES.map((t) => ({ id: t.id, label: t.label, subtitle: `@${t.id}`, checked: t.id === type() }))}
                  onSelect={(id) => setType(id)}
                />
              </div>
              <div class={s.field}>
                <div class={s.label}>{t("research.citeKey")}</div>
                <div class={cx(s.box, error()?.field === "citekey" && s.boxError)}>
                  <Show
                    when={editKey()}
                    fallback={
                      <button
                        type="button"
                        class={s.keyButton}
                        onClick={() => {
                          setEditKey(true);
                          queueMicrotask(() => keyInput?.focus());
                        }}
                      >
                        <span class={s.key}>@{key()}</span>
                        <PencilSmall size={12} class={s.pencil} />
                      </button>
                    }
                  >
                    <span class={s.key}>@</span>
                    <input
                      ref={keyInput}
                      class={cx(s.input, s.key)}
                      value={key()}
                      spellcheck={false}
                      aria-label={t("research.citeKey")}
                      onInput={(e) => {
                        setKey(e.currentTarget.value.trim());
                        if (error()?.field === "citekey") setError(null);
                      }}
                      onBlur={() => setEditKey(false)}
                    />
                  </Show>
                </div>
                <Show when={error()?.field === "citekey"}>
                  <div class={s.error}>{error()!.message}</div>
                </Show>
              </div>
            </div>
            <For each={fieldLayout(type(), present())}>
              {(row) => (
                <div class={row.length > 1 ? s.pair : undefined}>
                  <For each={row}>
                    {(name) => (
                      <Show
                        when={name !== "author"}
                        fallback={
                          <AuthorsField
                            authors={authors()}
                            setAuthors={setAuthors}
                            all={allAuthors()}
                            showAll={() => setAllAuthors(true)}
                          />
                        }
                      >
                        <div class={cx(s.field, name === "year" && row.length > 1 && s.year)}>
                          <div class={s.label}>{fieldLabel(name)}</div>
                          <input
                            class={cx(
                              s.box,
                              s.input,
                              issueFor(name) && !values()[name] && s.boxWarn,
                              error()?.field === name && s.boxError,
                            )}
                            value={values()[name] ?? ""}
                            placeholder={FIELD_PLACEHOLDER[name] ?? (requiredSet().has(name) ? "Required" : "Optional")}
                            spellcheck={name === "title"}
                            aria-label={fieldLabel(name)}
                            onInput={(e) => set(name, e.currentTarget.value)}
                          />
                          <Show when={error()?.field === name}>
                            <div class={s.error}>{error()!.message}</div>
                          </Show>
                          <Show when={!values()[name] && issueFor(name)}>
                            {(i) => (
                              <div class={s.hint}>
                                <span class={s.dot} aria-hidden="true" />
                                <span class={s.hintLabel}>{i().label}</span>
                                <Show when={i().fix === "fetch-crossref"}>
                                  <span class={s.sep}>·</span>
                                  <button type="button" class={s.fetch} disabled={fetching()} onClick={() => void crossref()}>
                                    {fetching() ? "Fetching…" : "Fetch from Crossref"}
                                  </button>
                                </Show>
                              </div>
                            )}
                          </Show>
                        </div>
                      </Show>
                    )}
                  </For>
                </div>
              )}
            </For>
            <Show when={error()?.field === "form"}>
              <div class={s.error}>{error()!.message}</div>
            </Show>
          </div>
        </Show>
      </Show>
      <div class={s.footer}>
        <div class={s.note}>{t("research.savedToRefsBibAndThe")}</div>
        <Button variant="secondary" size={30} onClick={close}>
          {t("research.cancel")}
        </Button>
        <Button variant="primary" size={30} loading={saving()} disabled={!form()} onClick={() => void save()}>
          {t("research.save")}
        </Button>
      </div>
    </Sheet>
  );
}

/** Author chips ("Cresswell, Ulla") · "+ 25 more" · "Add author…" input. */
function AuthorsField(props: {
  authors: string[];
  setAuthors: (a: string[]) => void;
  all: boolean;
  showAll: () => void;
}) {
  const [draft, setDraft] = createSignal("");
  const shown = () => (props.all ? props.authors : props.authors.slice(0, AUTHOR_CHIPS));
  const more = () => props.authors.length - shown().length;
  const add = () => {
    const name = draft().trim();
    if (!name) return;
    props.setAuthors([...props.authors, name]);
    setDraft("");
  };
  return (
    <div class={s.field}>
      <div class={s.label}>{t("research.authors")}</div>
      <div class={cx(s.box, s.chips)}>
        <For each={shown()}>
          {(a, i) => (
            <span class={s.chip}>
              {a}
              <button
                type="button"
                class={s.chipRemove}
                aria-label={`Remove ${a}`}
                onClick={() => props.setAuthors(props.authors.filter((_, k) => k !== i()))}
              >
                <Close size={8} />
              </button>
            </span>
          )}
        </For>
        <Show when={more() > 0}>
          <button type="button" class={s.more} onClick={props.showAll}>
            + {more()} {t("research.more")}
          </button>
        </Show>
        <input
          class={s.addAuthor}
          value={draft()}
          placeholder={t("research.addAuthor")}
          aria-label={t("research.addAuthor2")}
          onInput={(e) => setDraft(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !primaryKey(e)) {
              e.preventDefault();
              add();
            } else if (e.key === "Backspace" && !draft() && props.authors.length) {
              props.setAuthors(props.authors.slice(0, -1));
            }
          }}
          onBlur={add}
        />
      </div>
    </div>
  );
}
