import { createEffect, createMemo, createResource, createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { ComingSoonPill, COMING_SOON_TOOLTIP, Eyebrow, FilterSortButton, Pill, toast, Tooltip, UnofficialPill } from "~/components";
import { Import } from "~/design/icons";
import { animate, fadeTo, flip, move, reducedMotion, setInstant, spring } from "~/design/motion";
import { t as tr } from "~/i18n";
import { call, commands, inTauri, type TemplateInfo } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { openNewProject } from "~/features/projects/newProjectRequest";
import { subscribeFileDrops } from "~/features/folder/dragDrop";
import { ENGINE_LABEL } from "~/lib/format";
import { useScreenReady } from "~/shell/screens";
import { bootstrap } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import {
  galleryCards,
  galleryOrder,
  gallerySubtitle,
  matchesEngine,
  matchesFilter,
  shortCredit,
  templateMeta,
  type TemplateEngineFilter,
  type TemplateFilter,
} from "./model";
import s from "./TemplatesGallery.module.css";

const FILTER_LABELS: Record<TemplateFilter, string> = { all: "All", theses: "Theses", papers: "Papers" };

const ENGINE_LABELS: Record<TemplateEngineFilter, string> = { any: "Any engine", typst: "Typst", latex: "LaTeX" };

const EYEBROW: Record<TemplateFilter, string> = { all: "All templates", theses: "Thesis templates", papers: "Paper templates" };

/** 00D-tex deep link: open with the LaTeX engine filter (set before the view mounts). */
let pendingEngine: TemplateEngineFilter = "any";
export function setTemplatesEngineForScreen(engine: TemplateEngineFilter) {
  pendingEngine = engine;
}
function takePendingEngine(): TemplateEngineFilter {
  const engine = pendingEngine;
  pendingEngine = "any";
  return engine;
}

/** 00Q-tex-error deep link: show the import card's "not a template" state. */
const [screenImportError, setScreenImportError] = createSignal<string | null>(null);
export function setImportErrorForScreen(message: string | null) {
  setScreenImportError(message);
}

/** B7: card grid intro plays once per session, never on Back. */
let galleryIntroPlayed = false;

async function fetchTemplates(): Promise<TemplateInfo[]> {
  const r = await call(commands.templatesList());
  return r.ok ? r.data : [];
}

/** 00D templates gallery (registered for the `templates` route). */
export function TemplatesGallery() {
  const [list, { refetch }] = createResource(fetchTemplates);
  const [filter, setFilter] = createSignal<TemplateFilter>("all");
  const [engine, setEngine] = createSignal<TemplateEngineFilter>(takePendingEngine());
  useScreenReady(() => list.state === "ready" || list.state === "errored");
  let gridEl: HTMLDivElement | undefined;

  const all = () => galleryCards(galleryOrder(list() ?? []));
  const shown = createMemo(() => all().filter((t) => matchesFilter(t, filter()) && matchesEngine(t, engine())));

  const changeFilter = (value: TemplateFilter) => {
    if (!gridEl) {
      setFilter(value);
      return;
    }
    void flip(gridEl, () => {
      setFilter(value);
    }, { ghost: true });
  };

  const changeEngine = (value: TemplateEngineFilter) => {
    if (!gridEl) {
      setEngine(value);
      return;
    }
    void flip(gridEl, () => {
      setEngine(value);
    }, { ghost: true });
  };

  // B7: first appearance per session, 24 ms stagger (max 6 steps), never on Back.
  createEffect(() => {
    const state = list.state;
    if (state !== "ready" || galleryIntroPlayed || !gridEl) return;
    galleryIntroPlayed = true;
    queueMicrotask(() => {
      if (!gridEl) return;
      const cards = Array.from(gridEl.querySelectorAll<HTMLElement>("[data-template-card]"));
      cards.forEach((el, i) => {
        if (reducedMotion()) {
          fadeTo(el, { opacity: [0, 1] }, "base");
          return;
        }
        setInstant(el, { opacity: 0, y: 6 });
        animate(el, { opacity: 1, y: 0 }, { ...spring.default, delay: Math.min(i, 5) * 0.024 });
      });
    });
  });

  useToolbar(() => ({
    title: "Templates",
    subtitle: list()
      ? gallerySubtitle(all(), bootstrap()?.profile.university, engine(), shown().length)
      : undefined,
    trailing: (
      <FilterSortButton
        label={tr("shell.templates.filter")}
        filters={["show", "engine"]}
        sections={[
          {
            id: "show",
            label: "Show",
            value: filter(),
            options: (["all", "theses", "papers"] as const).map((value) => ({
              value,
              label: FILTER_LABELS[value],
              count: all().filter((t) => matchesFilter(t, value) && matchesEngine(t, engine())).length,
            })),
            onChange: (value) => changeFilter(value as TemplateFilter),
          },
          {
            id: "engine",
            label: "Engine",
            value: engine(),
            options: (["any", "typst", "latex"] as const).map((value) => ({
              value,
              label: ENGINE_LABELS[value],
              count: all().filter((t) => matchesFilter(t, filter()) && matchesEngine(t, value)).length,
            })),
            onChange: (value) => changeEngine(value as TemplateEngineFilter),
          },
        ]}
      />
    ),
  }));

  return (
    <div class={s.scroll}>
      <div class={s.content}>
        <section class={s.section} aria-label={EYEBROW[filter()]}>
          <div class={s.head}>
            <Eyebrow>{EYEBROW[filter()]}</Eyebrow>
            <button
              type="button"
              class={s.link}
              onClick={async () => {
                const r = await call(commands.templatesRevealFolder());
                if (!r.ok) toast.show({ title: tr("shell.templates.finderFailed"), meta: r.error.message, tone: "error" });
              }}
            >
              {tr("shell.templates.showInFinder")}
            </button>
          </div>
          <div ref={(el) => (gridEl = el)} class={s.grid}>
            <For each={shown()}>{(t) => <TemplateCard template={t} />}</For>
            <ImportCard
              engine={engine()}
              onImported={async (info) => {
                await refetch();
                requestAnimationFrame(() => {
                  const card = Array.from(gridEl?.querySelectorAll<HTMLElement>("[data-template-card]") ?? []).find(
                    (el) => el.dataset.flipKey === info.id,
                  );
                  card?.scrollIntoView({ block: "center" });
                });
              }}
            />
          </div>
        </section>
      </div>
    </div>
  );
}

function TemplateCard(props: { template: TemplateInfo }) {
  const t = () => props.template;
  const soon = () => t().coming_soon;
  let tile!: HTMLDivElement;
  const lift = (on: boolean) => !soon() && move(tile, { y: on ? -2 : 0 }, "snappy");
  const choose = () => {
    if (soon()) return;
    openNewProject({
      templateId: t().id,
      templateVariant: t().variant,
      kind: t().kinds[0],
      engine: t().engine,
      source: tr("newProject.source.templates"),
    });
  };
  const credit = () => (t().unofficial ? shortCredit(t().credit) : null);

  return (
    <article
      class={s.card}
      classList={{ [s.soon!]: soon() }}
      data-flip-key={t().id}
      data-template-card
      onPointerEnter={() => lift(true)}
      onPointerLeave={() => lift(false)}
    >
      <Tooltip content={COMING_SOON_TOOLTIP} disabled={!soon()}>
        <button
          type="button"
          class={s.tileButton}
          aria-label={soon() ? `${t().name} (coming soon)` : `New project from ${t().name}`}
          aria-disabled={soon() || undefined}
          onClick={choose}
          onFocus={() => lift(true)}
          onBlur={() => lift(false)}
        >
          <div ref={tile} class={s.tile}>
            <TemplatePreview template={t()} />
            <Show when={t().engine === "latex"}>
              <span class={s.engineBadge}>{ENGINE_LABEL[t().engine]}</span>
            </Show>
          </div>
        </button>
      </Tooltip>
      <div class={s.text}>
        <div class={s.title}>{t().name}</div>
        <div class={s.meta}>
          <span class={s.metaText}>{templateMeta(t())}</span>
          <Show when={t().badge}>
            <Pill shape="tag" tone={t().badge === "Default" ? "accent" : "neutral"} mono={t().badge_mono}>
              {t().badge}
            </Pill>
          </Show>
          <Show when={t().unofficial}>
            <UnofficialPill />
          </Show>
          <Show when={soon()}>
            <ComingSoonPill />
          </Show>
        </div>
        <Show when={credit()}>
          <div class={s.credit}>{credit()}</div>
        </Show>
      </div>
    </article>
  );
}

/**
 * "Import template…": a `.typ` file, a LaTeX folder (`.cls`/`.sty` + example
 * `main.tex`) or a zip. Folders can also be dropped on the card.
 */
async function importTemplate(path: string): Promise<TemplateInfo | null> {
  const r = await call(commands.templatesImport(path));
  if (!r.ok) return Promise.reject(r.error);
  toast.show({ title: `“${r.data.name}” imported`, meta: "It’s ready in the gallery and in New Project.", tone: "success" });
  return r.data;
}

async function pickTemplateFile(): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    directory: false,
    title: "Import template",
    filters: [{ name: "Templates", extensions: ["typ", "toml", "cls", "sty", "tex", "zip"] }],
  });
  return typeof picked === "string" ? picked : null;
}

function ImportCard(props: { engine: TemplateEngineFilter; onImported: (info: TemplateInfo) => void }) {
  let tile!: HTMLButtonElement;
  const [error, setError] = createSignal<string | null>(null);
  const message = () => error() ?? screenImportError();

  const run = async (path: string) => {
    setError(null);
    setScreenImportError(null);
    try {
      const info = await importTemplate(path);
      if (info) props.onImported(info);
    } catch (e) {
      const err = e as { message?: string; detail?: string | null };
      setError(err.detail || err.message || "Couldn’t import the template");
    }
  };

  const inside = (x: number, y: number) => {
    const r = tile.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  };
  onMount(() =>
    onCleanup(
      subscribeFileDrops((e) => {
        if (e.type === "leave") return;
        if (!inside(e.x, e.y)) return;
        if (e.type !== "drop") return;
        const path = e.paths[0];
        if (path) void run(path);
      }),
    ),
  );

  return (
    <div class={s.card} data-flip-key="__import" data-template-card>
      <button
        ref={tile}
        type="button"
        classList={{ [s.importTile!]: true, [s.importTileError!]: !!message() }}
        onPointerEnter={() => move(tile, { y: -2 }, "snappy")}
        onPointerLeave={() => move(tile, { y: 0 }, "snappy")}
        onClick={async () => {
          setScreenImportError(null);
          const path = await pickTemplateFile();
          if (path) await run(path);
          else if (!inTauri) {
            // Nothing to pick outside the app; keep whatever state is shown.
          }
        }}
      >
        <span class={s.disc}>
          <Import color="var(--c-accent)" />
        </span>
        <span class={s.importLabel}>{message() ? tr("shell.templates.tryAnother") : tr("shell.templates.import")}</span>
        <Show when={message()} fallback={<span class={s.importHint}>{props.engine === "latex" ? tr("shell.templates.importHint") : tr("shell.templates.importHintTypst")}</span>}>
          {(text) => (
            <span class={s.importError} role="alert">
              {text()}
            </span>
          )}
        </Show>
      </button>
      <div class={s.text}>
        <div class={s.importTitle}>{tr("shell.templates.ownTitle")}</div>
        <div class={s.importMeta}>{tr("shell.templates.ownMeta")}</div>
      </div>
    </div>
  );
}

// ── Previews ────────────────────────────────────────────────────────────────

/** Real preview (`twthumb://template/…`) once generated, else the design's typographic page. */
function TemplatePreview(props: { template: TemplateInfo }) {
  const [ready, setReady] = createSignal<string | null>(null);
  let img: HTMLImageElement | undefined;
  createEffect(() => {
    const src = props.template.preview_url;
    if (!src) return setReady(null);
    const url = rewriteSchemeUrl(src);
    const probe = new Image();
    probe.src = url;
    probe
      .decode()
      .then(() => {
        setReady(url);
        if (img) fadeTo(img, { opacity: [0, 1] }, "base");
      })
      .catch(() => setReady(null));
  });
  return (
    <div class={s.page}>
      <Show when={ready()} fallback={<MiniTemplatePage template={props.template} />}>
        <img ref={img} class={s.img} src={ready()!} alt="" draggable={false} />
      </Show>
    </div>
  );
}

const range = (n: number) => Array.from({ length: n }, (_, i) => i);

function MiniTemplatePage(props: { template: TemplateInfo }) {
  const t = () => props.template;
  const layout = () => {
    if (t().id === "latex-blank") return "report";
    if (t().id === "typst-blank") return "blank";
    if (t().badge === "Imported") return "title";
    if (t().universities.length > 0) return "title";
    if (t().badge === "IEEEtran" || t().id === "ieee-conference") return "ieee";
    if (t().engine === "latex" && (t().id === "acl-paper" || t().kinds.some((k) => k === "paper"))) return "acl";
    if (t().engine === "latex") return "title";
    return "report";
  };
  const caps = () => {
    const k = t().kinds[0];
    if (k === "bachelors-thesis") return "BACHELOR’S THESIS";
    if (k === "expose") return "EXPOSÉ";
    if (k === "phd-dissertation") return "DOCTORAL DISSERTATION";
    return "MASTER’S THESIS";
  };
  return (
    <Switch>
      <Match when={layout() === "title"}>
        <div class={s.miniTitle} aria-hidden="true">
          <div class={s.miniHead}>
            <span class={s.logo} />
            <span class={s.uni}>{t().universities[0]}</span>
          </div>
          <div class={s.gap30} />
          <div class={s.caps}>{caps()}</div>
          <div class={s.thesisTitle}>{tr("shell.templates.preview.thesisTitle")}</div>
          <div class={s.author}>{tr("shell.templates.preview.author")}</div>
          <div class={s.gap30} />
          <div class={s.foot}>{t().variant === "expose" ? "Supervisor: Prof. Dr. Name · Münster, date" : "Supervisor: Prof. Dr. Name · Submitted by: Author Name"}</div>
        </div>
      </Match>
      <Match when={layout() === "acl" || layout() === "ieee"}>
        <div class={s.miniPaper} aria-hidden="true">
          <div class={layout() === "ieee" ? s.ieeeTitle : s.paperTitle}>
            {layout() === "ieee" ? "Paper Title for an IEEE Conference" : "Paper Title Goes Here"}
          </div>
          <div class={s.byline}>
            {layout() === "ieee" ? "Author One · Author Two · Dept., University, City" : "First Author · Second Author · Affiliation"}
          </div>
          <div class={s.gap4} />
          <div class={s.columns}>
            <div class={s.column}>
              <div class={layout() === "ieee" ? s.colHead : `${s.colHead} ${s.center}`}>
                <Show when={layout() === "ieee"} fallback="Abstract">
                  <em>{tr("shell.templates.preview.abstract")}</em>—
                </Show>
              </div>
              <For each={range(4)}>{() => <div class={s.line} />}</For>
              <div class={s.line} style={{ width: "70%" }} />
              <div class={s.colHeadPad}>
                <div class={layout() === "ieee" ? `${s.colHead} ${s.tracked}` : s.colHead}>
                  {layout() === "ieee" ? "I. INTRODUCTION" : tr("shell.templates.preview.introduction")}
                </div>
              </div>
              <For each={range(5)}>{() => <div class={s.line} />}</For>
              <div class={s.line} style={{ width: "50%" }} />
            </div>
            <div class={s.column}>
              <For each={range(3)}>{() => <div class={s.line} />}</For>
              <div class={s.figure} />
              <For each={range(4)}>{() => <div class={s.line} />}</For>
              <div class={s.line} style={{ width: "60%" }} />
            </div>
          </div>
        </div>
      </Match>
      <Match when={layout() === "blank"}>
        <div class={s.miniReport} aria-hidden="true">
          <div class={s.reportTitle}>{tr("shell.templates.preview.blankTitle")}</div>
          <div class={s.reportByline}>{tr("shell.templates.preview.reportByline")}</div>
          <div class={s.gap6} />
          <div class={s.line} />
          <div class={s.line} />
          <div class={s.line} style={{ width: "55%" }} />
        </div>
      </Match>
      <Match when={layout() === "report"}>
        <div class={s.miniReport} aria-hidden="true">
          <div class={s.reportTitle}>{tr("shell.templates.preview.reportTitle")}</div>
          <div class={s.reportByline}>{tr("shell.templates.preview.reportByline")}</div>
          <div class={s.gap6} />
          <div class={s.reportHead}>{tr("shell.templates.preview.introduction")}</div>
          <For each={range(4)}>{() => <div class={s.line} />}</For>
          <div class={s.line} style={{ width: "55%" }} />
          <div class={s.gap3} />
          <div class={s.reportHead}>{tr("shell.templates.preview.method")}</div>
          <For each={range(3)}>{() => <div class={s.line} />}</For>
          <div class={s.line} style={{ width: "70%" }} />
        </div>
      </Match>
    </Switch>
  );
}
