import { t } from "~/i18n";
/**
 * 01C Add Paper sheet: big field with live lookup (debounced 250 ms, cached per
 * query), status ("✓ Found on arXiv" / "Looking up…" / "No match: add
 * manually"), result card with an editable cite key, Collection select, "Add to
 * To Read", footer links (BibTeX file, PDFs, Zotero), Cancel / Add Paper (⌘↩).
 * Opened from All Papers it gets a project picker (last opened project).
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show, untrack } from "solid-js";
import { Button, MenuPopover, Sheet, Spinner, toast, Toggle, cx, type MenuEntry } from "~/components";
import { call, commands, type LookupResult, type MetadataSource } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { bootstrap, projectById, projects } from "~/shell/stores";
import { projectNav } from "~/shell/projectNav";
import { projectLabel } from "./Cells";
import { ChevronSmall, FileCheck, FoundCheck, PencilSmall } from "./icons";
import { splitScheme } from "./model";
import { addPaper, closeAddPaper, openZoteroImport } from "./requests";
import { BrowserLink } from "~/features/browser/BrowserLink";
import { addBatch, bumpTick, collections, loadCollections, markFresh, navProjectId, refreshNav } from "./store";
import s from "./AddPaperSheet.module.css";

const SOURCE: Record<MetadataSource, string> = {
  arxiv: "arXiv",
  crossref: "Crossref",
  "semantic-scholar": "Semantic Scholar",
  pdf: "the PDF",
  bibtex: "BibTeX",
  zotero: "Zotero",
};

const cache = new Map<string, LookupResult>();
const lastCollection = new Map<string, string | null>();
let lastToRead = true;

/** Last opened (non-archived Typst) project, for All Papers' picker. */
function defaultProject(): string | undefined {
  const recent = bootstrap()?.recent_project?.id;
  const list = projects.list.filter((p) => !p.archived && !p.missing && p.engine === "typst");
  if (recent && list.some((p) => p.id === recent)) return recent;
  return [...list].sort((a, b) => (b.last_opened ?? "").localeCompare(a.last_opened ?? ""))[0]?.id;
}

export function AddPaperSheet() {
  const req = addPaper;
  const [projectId, setProjectId] = createSignal<string | undefined>();
  const [query, setQuery] = createSignal("");
  const [result, setResult] = createSignal<LookupResult | null>(null);
  const [looking, setLooking] = createSignal(false);
  const [collection, setCollection] = createSignal<string | null>(null);
  const [toRead, setToRead] = createSignal(true);
  const [keyEdit, setKeyEdit] = createSignal<string | null>(null);
  const [keyError, setKeyError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [menu, setMenu] = createSignal<"collection" | "project" | null>(null);
  let input: HTMLInputElement | undefined;
  let mirror: HTMLDivElement | undefined;
  let collectionBtn: HTMLButtonElement | undefined;
  let projectBtn: HTMLButtonElement | undefined;
  let keyInput: HTMLInputElement | undefined;

  // Reset on open.
  createEffect(
    on(req, (r) => {
      if (!r) return;
      const pid = r.projectId ?? defaultProject();
      setProjectId(pid);
      setQuery(r.query ?? "");
      setResult(r.result ?? null);
      setLooking(false);
      setKeyEdit(r.citekey ?? null);
      setKeyError(null);
      setError(null);
      setBusy(false);
      const sidebar = r.projectId && projectNav.collection && !collections[r.projectId]?.find((c) => c.id === projectNav.collection)?.queue ? projectNav.collection : null;
      setCollection(r.collection !== undefined ? r.collection : (sidebar ?? (pid ? (lastCollection.get(pid) ?? null) : null)));
      setToRead(lastToRead);
      if (pid && !collections[pid]) void loadCollections(pid);
      queueMicrotask(() => input?.focus());
    }),
  );

  // Live lookup: debounced 250 ms, cached per (project, query). A lookup that
  // fails (network) is not "no match": the sheet says so and offers Retry (01S).
  const [lookupFailed, setLookupFailed] = createSignal(false);
  const [retryTick, setRetryTick] = createSignal(0);
  let seq = 0;
  createEffect(
    on([query, projectId, retryTick], ([q, pid]) => {
      const text = q.trim();
      const my = ++seq;
      if (untrack(req)?.result && untrack(req)?.result?.query === q) return;
      if (!pid || text.length < 3) {
        setResult(null);
        setLookupFailed(false);
        setLooking(false);
        return;
      }
      const ck = `${pid}\n${text}`;
      const hit = cache.get(ck);
      if (hit) {
        setResult(hit);
        setLooking(false);
        return;
      }
      setLooking(true);
      const t = setTimeout(async () => {
        const r = await call(commands.importLookup(pid, text));
        if (my !== seq) return;
        setLooking(false);
        if (r.ok) {
          if (r.data.status !== "offline") cache.set(ck, r.data);
          setLookupFailed(false);
          setResult(r.data);
          setKeyEdit(untrack(req)?.citekey ?? null);
        } else {
          setLookupFailed(true);
          setResult(null);
        }
      }, 250);
      onCleanup(() => clearTimeout(t));
    }),
  );

  /** Clear the cached lookup for this query and run it again (01S "Retry"). */
  const retryLookup = () => {
    const pid = projectId();
    if (pid) cache.delete(`${pid}\n${query().trim()}`);
    setLookupFailed(false);
    setRetryTick((n) => n + 1);
  };

  const candidate = () => result()?.candidate ?? null;
  const status = () => result()?.status ?? null;
  const proposedKey = () => keyEdit() ?? candidate()?.citekey ?? "";
  const canAdd = () => !!projectId() && query().trim().length > 0 && !busy() && !keyError() && status() !== "duplicate";
  const project = () => (projectId() ? projectById(projectId()!) : undefined);
  const cols = createMemo(() => (projectId() ? (collections[projectId()!] ?? []) : []).filter((c) => !c.queue));
  const currentCol = () => cols().find((c) => c.id === collection());

  const close = () => closeAddPaper();

  const submit = async () => {
    const pid = projectId();
    if (!pid || !canAdd()) return;
    setBusy(true);
    setError(null);
    const r = await call(
      commands.importAdd(pid, {
        query: query().trim(),
        citekey: keyEdit() && (keyEdit() !== candidate()?.citekey || !!req()?.citekey) ? keyEdit() : null,
        collection: collection(),
        to_read: toRead(),
      }),
    );
    setBusy(false);
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    lastCollection.set(pid, collection());
    lastToRead = toRead();
    markFresh(pid, [r.data.row.citekey]);
    if (r.data.pending) addBatch(pid, { batch_id: r.data.pending.batch_id, items: [r.data.pending] });
    bumpTick(pid);
    if (navProjectId() === pid) void refreshNav(pid);
    toast.show({
      title: `Added @${r.data.row.citekey}`,
      meta: [project()?.title, toRead() ? "To Read" : null].filter(Boolean).join(" · "),
      tone: "success",
    });
    close();
  };

  const checkKey = async (value: string) => {
    setKeyEdit(value);
    const pid = projectId();
    const c = candidate();
    if (!pid || !c || !value || value === c.citekey) {
      setKeyError(value ? null : "Enter a cite key.");
      return;
    }
    const r = await call(commands.libraryCheckCitekey(pid, c.citekey, value));
    if (keyEdit() !== value) return;
    if (r.ok) setKeyError(r.data.valid ? null : (r.data.message ?? "Not a valid cite key."));
    else if (!/^[A-Za-z0-9_:\-.]+$/.test(value)) setKeyError("Only letters, digits and _ : - .");
    else setKeyError(null);
  };

  const pick = async (kind: "bib" | "pdf") => {
    const pid = projectId();
    if (!pid) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const chosen = await open({
        multiple: kind === "pdf",
        directory: false,
        filters: kind === "pdf" ? [{ name: "PDF", extensions: ["pdf"] }] : [{ name: "BibTeX", extensions: ["bib"] }],
      });
      const paths = chosen == null ? [] : Array.isArray(chosen) ? chosen : [chosen];
      if (!paths.length) return;
      const r = await call(commands.importPaths(pid, paths));
      if (!r.ok) {
        setError(r.error.message);
        return;
      }
      addBatch(pid, r.data);
      close();
    } catch (e) {
      setError(String(e));
    }
  };

  const syncScroll = () => {
    if (mirror && input) mirror.scrollLeft = input.scrollLeft;
  };

  const collectionItems = (): MenuEntry[] => [
    { id: "__none", label: "None", checked: collection() === null },
    ...cols().map((c) => ({
      id: c.id,
      label: c.name,
      checked: c.id === collection(),
      icon: <span class={s.menuDot} style={{ background: c.color ?? "var(--c-accent)" }} />,
    })),
  ];

  return (
    <Sheet open={!!req()} onClose={close} onConfirm={() => void submit()} width={680} label={t("research.addPaper")}>
      <div class={s.head}>
        <span class={s.eyebrow}>{t("research.addPaper")}</span>
        <Show
          when={!req()?.projectId}
          fallback={<span class={s.target}>{t("research.addsTo")} {project() ? projectLabel(project()!.id) : "this"} {t("research.library")}</span>}
        >
          <span class={s.target}>
            {t("research.addsTo")}{" "}
            <button ref={projectBtn} type="button" class={s.inlineSelect} onClick={() => setMenu("project")} aria-haspopup="menu">
              {project() ? (project()!.short_title ?? project()!.title) : "Choose a project"}
              <ChevronSmall />
            </button>{" "}
            {t("research.library")}
          </span>
        </Show>
      </div>

      <div class={s.fieldBlock}>
        <label class={s.prompt} for="add-paper-field">
          {t("research.pasteADOIArXivLinkOr")}
        </label>
        <div class={s.fieldRow}>
          <div class={s.fieldWrap}>
            <div ref={mirror} class={s.mirror} aria-hidden="true">
              <span class={s.scheme}>{splitScheme(query()).scheme}</span>
              {splitScheme(query()).rest}
            </div>
            <input
              ref={input}
              id="add-paper-field"
              class={s.input}
              value={query()}
              spellcheck={false}
              autocomplete="off"
              onInput={(e) => {
                setQuery(e.currentTarget.value);
                syncScroll();
              }}
              onScroll={syncScroll}
              onKeyUp={syncScroll}
            />
          </div>
          <span class={s.status} aria-live="polite">
            <Show when={!looking()} fallback={<><Spinner size={14} /> {t("research.lookingUp")}</>}>
              <Show when={status() === "found" && candidate()}>
                <FoundCheck /> {t("research.foundOn")} {SOURCE[candidate()!.source]}
              </Show>
              <Show when={lookupFailed()}>
                <span class={s.warn}>
                  <span class={s.dot} aria-hidden="true" /> {t("library.couldntReachCrossref")}
                  {" · "}
                  <button type="button" class={s.linkButton} onClick={retryLookup}>
                    {t("library.retry")}
                  </button>
                </span>
              </Show>
              <Show when={status() === "not-found"}>
                <span class={s.muted}>{t("research.noMatchAddManually")}</span>
              </Show>
              <Show when={status() === "offline"}>
                <span class={s.muted}>
                  <span class={cx(s.dot, s.dotOffline)} aria-hidden="true" /> {t("library.offlineWillLookUp")}
                </span>
              </Show>
              <Show when={status() === "duplicate"}>
                <span class={s.warn}>{t("research.alreadyInLibrary")}</span>
              </Show>
            </Show>
          </span>
        </div>
      </div>

      <Show when={lookupFailed() || status() === "offline"}>
        <p class={s.lookupNote}>
          {lookupFailed()
            ? t("library.lookupFailedMeta")
            : t("library.offlineLookupMeta")}
        </p>
      </Show>

      <Show when={!candidate() && req()?.citekey}>
        <div class={s.keptKey}>
          {t("research.keepsTheCiteKey")} <span class={s.key}>@{req()!.citekey}</span> {t("research.usedInYourManuscript")}
        </div>
      </Show>

      <Show when={candidate()}>
        {(c) => (
          <div class={s.card}>
            <div class={s.thumb}>
              <Show
                when={c().thumb_url}
                fallback={
                  <>
                    <div class={s.thumbTitle}>{c().title}</div>
                    <div class={s.thumbAuthors}>{c().authors_short}</div>
                    <div class={s.thumbLines}>
                      <For each={[100, 100, 92, 100, 100, 70, 100, 86]}>{(w) => <span style={{ width: `${w}%` }} />}</For>
                    </div>
                  </>
                }
              >
                <img src={rewriteSchemeUrl(c().thumb_url!)} alt="" />
              </Show>
            </div>
            <div class={s.cardText}>
              <div class={s.cardTitle}>{c().title}</div>
              <div class={s.keyRow}>
                <Show
                  when={keyEdit() !== null}
                  fallback={
                    <>
                      <span class={s.key}>@{proposedKey()}</span>
                      <button
                        type="button"
                        class={s.pencil}
                        aria-label={t("research.editCiteKey")}
                        onClick={() => {
                          setKeyEdit(proposedKey());
                          queueMicrotask(() => keyInput?.select());
                        }}
                      >
                        <PencilSmall />
                      </button>
                    </>
                  }
                >
                  <span class={s.key}>@</span>
                  <input
                    ref={keyInput}
                    class={cx(s.keyInput, !!keyError() && s.keyInvalid)}
                    value={keyEdit() ?? ""}
                    aria-label={t("research.citeKey")}
                    spellcheck={false}
                    size={Math.max(8, (keyEdit() ?? "").length + 1)}
                    onInput={(e) => void checkKey(e.currentTarget.value.trim())}
                    onKeyDown={(e) => {
                      if (e.key === "Escape") {
                        e.stopPropagation();
                        setKeyEdit(null);
                        setKeyError(null);
                      }
                    }}
                  />
                  <Show when={keyError()}>
                    <span class={s.keyError}>{keyError()}</span>
                  </Show>
                </Show>
              </div>
              <div class={s.byline}>{[c().authors_short, c().venue, c().year].filter((x) => x != null && x !== "").join(" · ")}</div>
              <div class={s.pdfLine}>
                <Show
                  when={c().pdf}
                  fallback={
                    <>
                      <FileCheck color="var(--c-text-4)" />
                      <span>
                        {t("research.noOpenAccessPDF")} <span class={s.muted}>· {c().bibtex_ready ? "BibTeX ready" : "BibTeX from metadata"}</span>
                      </span>
                    </>
                  }
                >
                  {(pdf) => (
                    <>
                      <FileCheck color="var(--c-success)" />
                      <span>
                        {t("research.pDFFound")}{pdf().open_access ? " (open access)" : ""}{" "}
                        <span class={s.muted}>
                          {pdf().pages ? `· ${pdf().pages} pages ` : ""}
                          {c().bibtex_ready ? "· BibTeX ready" : ""}
                        </span>
                      </span>
                    </>
                  )}
                </Show>
              </div>
            </div>
          </div>
        )}
      </Show>

      <div class={s.rows}>
        <div class={s.row}>
          <span class={s.rowLabel}>{t("research.collection")}</span>
          <button ref={collectionBtn} type="button" class={s.select} aria-haspopup="menu" onClick={() => setMenu("collection")}>
            <Show when={currentCol()} fallback={<span class={s.selectNone}>{t("research.none")}</span>}>
              {(cc) => (
                <>
                  <span class={s.dot} style={{ background: cc().color ?? "var(--c-accent)" }} />
                  {cc().name}
                </>
              )}
            </Show>
            <ChevronSmall color="var(--c-text-4)" />
          </button>
        </div>
        <div class={cx(s.row, s.rowLast)}>
          <span class={s.rowText}>
            <span class={s.rowLabel}>{t("research.addToToRead")}</span>
            <span class={s.rowSub}>{t("research.showsUpInReadingUpNext")}</span>
          </span>
          <Toggle checked={toRead()} onChange={setToRead} label={t("research.addToToRead")} />
        </div>
      </div>

      <Show when={error()}>
        <div class={s.error}>{error()}</div>
      </Show>

      <div class={s.footer}>
        <div class={s.links}>
          <button type="button" class={s.link} onClick={() => void pick("bib")}>
            {t("research.importBibTeXFile")}
          </button>
          <button type="button" class={s.link} onClick={() => void pick("pdf")}>
            {t("research.choosePDFs")}
          </button>
          <button type="button" class={s.link} disabled={!projectId()} onClick={() => projectId() && openZoteroImport(projectId()!)}>
            {t("research.importFromZotero")}
          </button>
        </div>
        <Button variant="secondary" size={30} onClick={close}>
          {t("research.cancel")}
        </Button>
        <Button variant="primary" size={30} disabled={!canAdd()} loading={busy()} onClick={() => void submit()}>
          {t("research.addPaper")}
        </Button>
      </div>
      <BrowserLink variant="sheet" />

      <MenuPopover
        open={menu() === "collection"}
        onClose={() => setMenu(null)}
        anchor={collectionBtn}
        placement="bottom-end"
        width={220}
        label={t("research.collection")}
        items={collectionItems()}
        onSelect={(id) => setCollection(id === "__none" ? null : id)}
      />
      <MenuPopover
        open={menu() === "project"}
        onClose={() => setMenu(null)}
        anchor={projectBtn}
        placement="bottom-end"
        width={260}
        label={t("research.project")}
        items={projects.list
          .filter((p) => !p.archived && !p.missing && p.engine === "typst")
          .map((p) => ({ id: p.id, label: p.title, checked: p.id === projectId() }))}
        onSelect={(id) => {
          setProjectId(id);
          setCollection(lastCollection.get(id) ?? null);
          if (!collections[id]) void loadCollections(id);
        }}
      />
    </Sheet>
  );
}
