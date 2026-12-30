/**
 * Document Settings (Issue 2 §6 + Issue 2b §B6–§B9, artboard 04A). Left: the
 * template form (or `template.typ` in Typst mode); right: the live 2-up spread
 * of the parts before and after the main text. Every change is an AST-precise
 * edit of `template.typ` through the DocumentStore (`frontmatter_*` commands),
 * so it recompiles and is undoable.
 *
 * Field ⇄ page goes through the template's markers (`DocumentInfoDto.markers`,
 * fetched once per compile rev): focusing a field outlines each of its boxes;
 * a click inside a box focuses + flashes that field; a click on a page of a
 * toggleable part highlights its Document Parts row (the toggle is untouched).
 * Clicks never open the source here.
 */
import { createEffect, createSignal, Match, on, onCleanup, onMount, Show, Switch, untrack } from "solid-js";
import { Button } from "~/components/Button";
import { EmptyState } from "~/components/EmptyState";
import { SegmentedControl } from "~/components/SegmentedControl";
import { TypeOut } from "~/components/TypeOut";
import { Swap } from "~/design/motion";
import { TypstEditor } from "~/features/write/TypstEditor";
import { createOutline, OutlineController } from "~/features/write/OutlineController";
import { openInEditor } from "~/features/write/nav";
import { writeSession } from "~/features/write/session";
import type { PreviewOverlay } from "~/features/preview/api";
import { call, commands, events, inTauri, type DocumentInfoDto, type PageInfo } from "~/ipc/client";
import type { Route } from "~/shell/router";
import { settings as settingsSlot } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { useToolbar } from "~/shell/toolbarStore";
import { t } from "~/i18n";
import type { FormContext } from "./context";
import { TitlePageSection } from "./FieldRows";
import { FrontMatterList } from "./FrontMatterList";
import {
  fieldAtOffset,
  fieldAtPoint,
  fieldMarkers,
  focusOffset,
  mainTextPagesLabel,
  overlaysFromBoxes,
  overlaysFromMarkers,
  pageOverlay,
  partsAtPage,
  spreadPages,
} from "./model";
import { PreviewColumn } from "./PreviewColumn";
import { createFrontMatterStore } from "./store";
import { TypographySection } from "./TypographySection";
import { CompilerSection } from "./CompilerSection";
import s from "./FrontMatterView.module.css";

type Mode = "form" | "typst" | "latex";

const [focusRequest, setFocusRequest] = createSignal<string | null>(null);
/** Focus a field once the view is mounted and loaded (04A deep link focuses Title). */
export function requestFieldFocus(key: string) {
  setFocusRequest(key);
}

const [modeRequest, setModeRequest] = createSignal<Mode | null>(null);
/** Switch Form | Typst from outside (deep links). */
export function requestMode(mode: Mode) {
  setModeRequest(mode);
}

type PartClick = { key: string; hold: boolean; spread: boolean };
const [partClickRequest, setPartClickRequest] = createSignal<PartClick | null>(null);
/**
 * Deep links: act as if the first page of part `key` was clicked. `hold` keeps
 * the highlight on (screenshots); `spread` shows just the title page and that page.
 */
export function requestPartClick(key: string, opts: { hold?: boolean; spread?: boolean } = {}) {
  setPartClickRequest({ key, hold: !!opts.hold, spread: !!opts.spread });
}

/** Moving focus between fields shouldn't blink the overlay off and on. */
const OVERLAY_CLEAR_DELAY_MS = 120;
/** How long a part row stays highlighted after a click on its page (§B8). */
export const PART_HIGHLIGHT_MS = 1200;

export type PageHit = { page: number; x_pt: number; y_pt: number };

export default function FrontMatterView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  return (
    <Show when={projectId()} keyed>
      {(id) => <FrontMatterScreen projectId={id} />}
    </Show>
  );
}

export function FrontMatterScreen(props: { projectId: string }) {
  // Stable for the screen's lifetime (the route view re-creates it per project).
  const projectId = untrack(() => props.projectId);
  const store = createFrontMatterStore(projectId);
  const session = writeSession(projectId);
  const outline = createOutline(() => projectId);
  const [mode, setMode] = createSignal<Mode>("form");
  const [focused, setFocused] = createSignal<string | null>(null);
  const [overlays, setOverlays] = createSignal<PreviewOverlay[]>([]);
  const [flashKey, setFlashKey] = createSignal<string | null>(null);
  const [docInfo, setDocInfo] = createSignal<DocumentInfoDto | null>(null);
  /** Compile rev whose document info has answered (the 04A-tex screen gate). */
  const [infoSettledRev, setInfoSettledRev] = createSignal<number | undefined>(undefined);
  const [overlayPending, setOverlayPending] = createSignal(false);
  const [highlightKeys, setHighlightKeys] = createSignal<readonly string[]>([]);
  const [foundPage, setFoundPage] = createSignal<PreviewOverlay[]>([]);
  const [spreadOverride, setSpreadOverride] = createSignal<number[] | null>(null);
  const [configOffset, setConfigOffset] = createSignal<number | undefined>(undefined);
  const fieldEls = new Map<string, HTMLElement>();
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  let highlightTimer: ReturnType<typeof setTimeout> | undefined;
  let overlayToken = 0;

  useToolbar(() => ({ title: t("frontmatter.title"), hidden: true }));
  useScreenReady(
    () =>
      (!!store.form() || !!store.loadError()) &&
      !overlayPending() &&
      // LaTeX: the 04A-tex preview shows the first compiled spread, its pages picked by the document info.
      (!store.form()?.latex || (!!session.compile()?.pages.length && infoSettledRev() === session.compile()?.rev)),
  );

  onMount(() => void store.load());
  onCleanup(() => store.dispose());

  // ── Sync with template.typ edits made elsewhere (Typst mode, Manuscript, disk) ──
  createEffect(
    on(
      () => session.compile()?.rev,
      (rev) => {
        if (rev === undefined) return;
        store.refetch();
        void refreshDocInfo();
        if (focused()) void refreshOverlay(focused());
      },
    ),
  );
  if (inTauri) {
    const path = () => store.form()?.path ?? "template.typ";
    const unlisten = [
      events.docPatched.listen((e) => e.payload.project_id === projectId && e.payload.path === path() && store.refetch()),
      events.docExternal.listen((e) => e.payload.project_id === projectId && e.payload.path === path() && store.refetch()),
    ];
    onCleanup(() => unlisten.forEach((p) => void p.then((f) => f())));
  }

  // Document info (markers, page ranges) is cached per compile rev.
  let infoRev: number | undefined;
  let infoLoad: Promise<DocumentInfoDto | null> | null = null;
  const loadDocInfo = (): Promise<DocumentInfoDto | null> => {
    const rev = session.compile()?.rev;
    if (infoLoad && rev === infoRev) return infoLoad;
    infoRev = rev;
    const p = call(commands.engineDocumentInfo(projectId)).then((r) => {
      if (p === infoLoad) setInfoSettledRev(rev);
      if (!r.ok) return docInfo();
      if (p === infoLoad) setDocInfo(r.data);
      return r.data;
    });
    infoLoad = p;
    return p;
  };
  const refreshDocInfo = () => void loadDocInfo();

  // ── Field focus → overlay on the page ──
  const refreshOverlay = async (key: string | null) => {
    const token = ++overlayToken;
    const f = key ? store.form()?.fields.find((x) => x.key === key) : undefined;
    if (!f) return setOverlays([]);
    setOverlayPending(true);
    const info = await loadDocInfo();
    if (token !== overlayToken) return;
    if (info && fieldMarkers(info.markers, f.key).length) {
      setOverlayPending(false);
      return setOverlays(overlaysFromMarkers(info.markers, f.key, f.label));
    }
    // Templates without markers for this field: ask the engine where the value's source renders.
    const offset = focusOffset(f);
    if (offset == null) {
      setOverlayPending(false);
      return setOverlays([]);
    }
    const r = await call(commands.engineJumpFromCursor(projectId, store.form()!.path, offset));
    if (token !== overlayToken) return;
    setOverlayPending(false);
    if (!r.ok) console.warn("[frontmatter] jump_from_cursor failed", r.error);
    setOverlays(r.ok ? overlaysFromBoxes(r.data, session.compile()?.pages ?? [], f.label) : []);
  };

  const onFocusField = (key: string | null) => {
    clearTimeout(clearTimer);
    if (key) {
      setFocused(key);
      void refreshOverlay(key);
    } else {
      clearTimer = setTimeout(() => {
        setFocused(null);
        overlayToken++;
        setOverlays([]);
      }, OVERLAY_CLEAR_DELAY_MS);
    }
  };
  onCleanup(() => {
    clearTimeout(clearTimer);
    clearTimeout(highlightTimer);
  });

  const focusField = (key: string, flash: boolean) => {
    const el = fieldEls.get(key);
    if (!el) return false;
    el.focus({ preventScroll: true });
    el.scrollIntoView?.({ block: "nearest" });
    if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) el.setSelectionRange(el.value.length, el.value.length);
    if (flash) {
      setFlashKey(null);
      setFlashKey(key);
    }
    return true;
  };

  createEffect(() => {
    const m = modeRequest();
    if (!m || !store.form()) return;
    setMode(m);
    setModeRequest(null);
  });

  // Deep-link / programmatic focus requests.
  createEffect(() => {
    const key = focusRequest();
    if (!key || !store.form()) return;
    queueMicrotask(() => {
      if (focusField(key, false)) setFocusRequest(null);
    });
  });

  // ── Click on the page → field or part (never the source) ──
  const showField = (key: string) => {
    if (mode() !== "form") setMode("form");
    queueMicrotask(() => focusField(key, true));
  };

  /** Highlight the rows of the parts on a page (scrolled into view by the list) and outline the page with their names. */
  const showParts = (keys: readonly string[], page: number, hold = false) => {
    const rows = (store.form()?.front_matter ?? []).filter((r) => keys.includes(r.key));
    if (!rows.length) return;
    if (mode() !== "form") setMode("form");
    clearTimeout(highlightTimer);
    setHighlightKeys(rows.map((r) => r.key));
    setFoundPage(pageOverlay(page, session.compile()?.pages ?? [], rows.map((r) => r.label).join(" · ")));
    if (!hold)
      highlightTimer = setTimeout(() => {
        setHighlightKeys([]);
        setFoundPage([]);
      }, PART_HIGHLIGHT_MS);
  };

  const onPageClick = async (hit: PageHit) => {
    const info = await loadDocInfo();
    const f = store.form();
    if (!f) return;
    const fieldKey = info ? fieldAtPoint(info.markers, hit) : undefined;
    if (fieldKey && f.fields.some((x) => x.key === fieldKey)) return showField(fieldKey);
    const partKeys = info ? partsAtPage(info.markers, hit.page, info) : [];
    if (partKeys.length) return showParts(partKeys, hit.page);
    // Templates without field markers: map the click through the value's source range.
    if (info?.markers.some((m) => m.kind === "field")) return;
    const r = await call(commands.engineJumpFromClick(projectId, hit.page, hit.x_pt, hit.y_pt));
    const jump = r.ok ? r.data : null;
    if (!jump || jump.kind !== "source" || jump.path !== f.path) return;
    const field = fieldAtOffset(f.fields, jump.offset);
    if (field) showField(field.key);
  };

  // Deep link: a click on the first page of a part.
  createEffect(() => {
    const req = partClickRequest();
    if (!req || !store.form()) return;
    void loadDocInfo().then((info) => {
      const marker = info?.markers.find((m) => m.kind === "part" && m.key === req.key);
      if (!marker || partClickRequest() !== req) return;
      setPartClickRequest(null);
      if (req.spread) setSpreadOverride([0, marker.page]);
      showParts([req.key], marker.page, req.hold);
    });
  });

  const pages = (all: PageInfo[]) => spreadOverride()?.filter((p) => p < all.length) ?? spreadPages(all, docInfo());
  const allOverlays = () => [...foundPage(), ...overlays()];
  const latexMode = () => !!store.form()?.latex;

  const ctx: FormContext = {
    projectId,
    store,
    onFocusField,
    registerField: (key, el) => fieldEls.set(key, el),
    flashKey,
    highlightKeys,
    mainTextPages: () => mainTextPagesLabel(docInfo()),
    openSource: (offset) => {
      if (offset != null) setConfigOffset(offset);
      setMode(latexMode() ? "latex" : "typst");
    },
  };

  return (
    <div class={s.view}>
      <OutlineController projectId={projectId} store={outline} currentFile={() => null} open={(t) => openInEditor(t, projectId)} />
      <div class={s.formPane}>
        <header class={s.header} data-tauri-drag-region>
          <div class={s.titles} data-tauri-drag-region>
            <h1 class={s.title}>{t("frontmatter.title")}</h1>
            <div class={s.subtitle}>
              <TypeOut text={[`${t("frontmatter.writtenTo")} `, { text: store.form()?.path ?? "template.typ", class: s.mono }]} />
            </div>
          </div>
          <Button variant="link" onClick={() => settingsSlot.open("project")}>
            {t("shell.settings.frontmatter.projectSettings")}
          </Button>
          <SegmentedControl
            label={t("frontmatter.editingMode")}
            variant="toolbar"
            value={mode()}
            onChange={(m) => {
              if (m === "form") void store.load();
              else void store.flush();
              setMode(m);
            }}
            options={[
              { value: "form", label: t("frontmatter.form") },
              { value: latexMode() ? "latex" : "typst", label: latexMode() ? t("frontmatter.latex") : t("frontmatter.typst") },
            ]}
          />
        </header>
        <Show when={store.form()?.parse_error}>
          {(err) => (
            <div class={s.parseError} role="status">
              <span class={s.parseDot} aria-hidden="true" />
              <span>
                <strong>
                  {t("frontmatter.parseError", { line: err().line ? t("frontmatter.parseLine", { line: err().line! }) : "" })}
                </strong>{" "}
                {mode() === "form" ? t("frontmatter.parsePaused") : err().message}
              </span>
            </div>
          )}
        </Show>
        <Swap key={mode()} fade="base" class={s.modeSwap}>
          {(m) => (
            <Switch>
              <Match when={m === "typst" || m === "latex"}>
                <div class={s.editor}>
                  <TypstEditor
                    projectId={projectId}
                    path={store.form()?.path ?? "template.typ"}
                    ariaLabel={m === "latex" ? t("frontmatter.latex") : t("write.editor.templateAria")}
                    scrollTo={configOffset()}
                    onLoad={(_, view) => {
                      if (m !== "typst") return;
                      const i = view.state.doc.toString().indexOf("#let config");
                      setConfigOffset(i >= 0 ? i : 0);
                    }}
                    onDocChange={() => store.refetch()}
                  />
                </div>
              </Match>
              <Match when={store.loadError() && !store.form()}>
                <EmptyState title={t("frontmatter.readFailed")} message={store.loadError()!.message} />
              </Match>
              <Match when={store.form()}>
                <div class={s.scroll} classList={{ [s.frozen!]: store.frozen() }} aria-disabled={store.frozen() || undefined}>
                  <TitlePageSection ctx={ctx} />
                  <FrontMatterList ctx={ctx} />
                  <TypographySection ctx={ctx} />
                  <CompilerSection ctx={ctx} />
                </div>
              </Match>
            </Switch>
          )}
        </Swap>
      </div>
      <Show when={store.form()} fallback={<div class={s.previewPlaceholder} />}>
        {(f) => (
          <PreviewColumn
            projectId={projectId}
            form={f()}
            frozen={store.frozen()}
            pages={pages}
            overlays={allOverlays}
            onPageClick={(hit) => void onPageClick(hit)}
            onTemplateSwitched={() => void store.load()}
          />
        )}
      </Show>
    </div>
  );
}
