import { t } from "~/i18n";
/**
 * 01F Import from Zotero: detected library (path, Better BibTeX), "202 of 214
 * items selected · 186 PDFs", collection checkboxes, "Import collections as
 * collections" / "Import PDF annotations as highlights", "Choose another
 * library…", Import N papers (runs in the background; rows appear as pending).
 */
import { createEffect, createSignal, For, on, Show } from "solid-js";
import { Button, Sheet, Spinner, toast, Toggle, cx } from "~/components";
import { CheckBold } from "~/design/icons";
import { call, commands, type ImportScan } from "~/ipc/client";
import { projectLabel } from "./Cells";
import { Folder, FoundCheck } from "./icons";
import { zoteroSelection } from "./model";
import { closeZoteroImport, zotero } from "./requests";
import { addBatch } from "./store";
import s from "./ZoteroSheet.module.css";

export function ZoteroSheet() {
  const [scan, setScan] = createSignal<ImportScan | null>(null);
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [selected, setSelected] = createSignal<ReadonlySet<string>>(new Set());
  const [asCollections, setAsCollections] = createSignal(true);
  const [annotations, setAnnotations] = createSignal(true);
  const [busy, setBusy] = createSignal(false);

  const adopt = (sc: ImportScan | null) => {
    setScan(sc);
    setSelected(new Set(sc?.collections.map((c) => c.id) ?? []));
    setAnnotations((sc?.annotations ?? 0) > 0);
  };

  createEffect(
    on(zotero, async (req) => {
      if (!req) return;
      setError(null);
      setBusy(false);
      if (req.scan) {
        adopt(req.scan);
        if (req.deselect?.length) setSelected((cur) => new Set([...cur].filter((id) => !req.deselect!.includes(id))));
        return;
      }
      adopt(null);
      setLoading(true);
      const r = await call(commands.importDetectZotero());
      setLoading(false);
      if (r.ok) adopt(r.data);
      else setError(r.error.message);
    }),
  );

  const chooseLibrary = async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const dir = await open({ directory: true, multiple: false, title: "Choose your Zotero data folder" });
      if (typeof dir !== "string") return;
      setLoading(true);
      setError(null);
      const r = await call(commands.importScan({ kind: "zotero", path: dir }));
      setLoading(false);
      if (r.ok) adopt(r.data);
      else setError(r.error.message);
    } catch (e) {
      setLoading(false);
      setError(String(e));
    }
  };

  const counts = () => (scan() ? zoteroSelection(scan()!, selected()) : { items: 0, pdfs: 0 });
  const allSelected = () => !!scan() && selected().size === scan()!.collections.length;
  const toggle = (id: string) =>
    setSelected((cur) => {
      const n = new Set(cur);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  const run = async () => {
    const req = zotero();
    const sc = scan();
    if (!req || !sc || counts().items === 0) return;
    setBusy(true);
    const r = await call(
      commands.importRun(req.projectId, sc.source, {
        collections: allSelected() ? [] : [...selected()],
        import_collections: asCollections(),
        import_annotations: annotations() && sc.annotations > 0,
      }),
    );
    setBusy(false);
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    addBatch(req.projectId, r.data);
    toast.show({ title: `Importing ${counts().items} papers from Zotero`, meta: "They appear in the library as they’re ready.", tone: "info" });
    closeZoteroImport();
  };

  return (
    <Sheet open={!!zotero()} onClose={closeZoteroImport} onConfirm={() => void run()} width={680} label={t("research.importFromZotero2")}>
      <div class={s.head}>
        <span class={s.eyebrow}>{t("research.importFromZotero2")}</span>
        <span class={s.target}>{t("research.addsTo")} {zotero() ? projectLabel(zotero()!.projectId, "this") : "this"} {t("research.library")}</span>
      </div>

      <Show
        when={scan()}
        fallback={
          <div class={s.notFound}>
            <Show when={loading()} fallback={<span>{error() ?? "Zotero wasn’t found in its default place (~/Zotero)."}</span>}>
              <Spinner size={16} /> <span>{t("research.lookingForYourZoteroLibrary")}</span>
            </Show>
          </div>
        }
      >
        {(sc) => (
          <>
            <div class={s.summary}>
              <div class={s.path}>
                <span class={s.mono}>{sc().display_path}</span>
                <Show when={sc().better_bibtex}>
                  {"  ·  "}{t("research.betterBibTeXKeysFound")}
                </Show>
              </div>
              <div class={s.bigRow}>
                <div class={s.big}>
                  {counts().items} {t("research.of")} {sc().items} {t("research.itemsSelected")} <span class={s.bigDot}>·</span> {counts().pdfs} {t("research.pDFs")}
                </div>
                <span class={s.badge}>
                  <FoundCheck /> {sc().annotations > 0 ? "Zotero 7" : "Zotero"}
                </span>
              </div>
            </div>

            <Show when={sc().collections.length}>
              <div class={s.collections}>
                <div class={s.colHead}>
                  <span class={s.eyebrow}>{t("research.collections")}</span>
                  <button
                    type="button"
                    class={s.selectAll}
                    onClick={() => setSelected(allSelected() ? new Set<string>() : new Set(sc().collections.map((c) => c.id)))}
                  >
                    {allSelected() ? "Select none" : "Select all"}
                  </button>
                </div>
                <div class={s.colList}>
                  <For each={sc().collections}>
                    {(c) => {
                      const on = () => selected().has(c.id);
                      return (
                        <button type="button" role="checkbox" aria-checked={on()} class={s.colRow} onClick={() => toggle(c.id)}>
                          <span class={cx(s.check, on() && s.checkOn)}>
                            <Show when={on()}>
                              <CheckBold size={10} strokeWidth={1.6} color="#FFFFFF" />
                            </Show>
                          </span>
                          <Folder color="var(--c-text-4)" />
                          <span class={cx(s.colName, !on() && s.colOff)}>{c.name}</span>
                          <span class={s.colCount}>{c.count}</span>
                        </button>
                      );
                    }}
                  </For>
                </div>
              </div>
            </Show>

            <div class={s.rows}>
              <div class={s.row}>
                <span class={s.rowText}>
                  <span class={s.rowLabel}>{t("research.importCollectionsAsCollections")}</span>
                  <span class={s.rowSub}>{t("research.keepsYourZoteroFoldersInThe")}</span>
                </span>
                <Toggle checked={asCollections()} onChange={setAsCollections} label={t("research.importCollectionsAsCollections")} />
              </div>
              <div class={cx(s.row, s.rowLast)}>
                <span class={s.rowText}>
                  <span class={s.rowLabel}>{t("research.importPDFAnnotationsAsHighlights")}</span>
                  <span class={s.rowSub}>
                    {sc().annotations > 0 ? "Zotero 7 highlights and their comments" : "No Zotero 7 annotations found"}
                  </span>
                </span>
                <Toggle
                  checked={annotations()}
                  onChange={setAnnotations}
                  disabled={sc().annotations === 0}
                  label={t("research.importPDFAnnotationsAsHighlights")}
                />
              </div>
            </div>
            <Show when={error()}>
              <div class={s.error}>{error()}</div>
            </Show>
          </>
        )}
      </Show>

      <div class={s.footer}>
        <div class={s.links}>
          <button type="button" class={s.link} onClick={() => void chooseLibrary()}>
            {scan() ? "Choose another library…" : "Choose library…"}
          </button>
        </div>
        <Button variant="secondary" size={30} onClick={closeZoteroImport}>
          {t("research.cancel")}
        </Button>
        <Button variant="primary" size={30} disabled={!scan() || counts().items === 0} loading={busy()} onClick={() => void run()}>
          {scan() ? `Import ${counts().items} ${counts().items === 1 ? "paper" : "papers"}` : "Import"}
        </Button>
      </div>
    </Sheet>
  );
}
