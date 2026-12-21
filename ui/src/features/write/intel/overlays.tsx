/**
 * Glass menus of editor intelligence, rendered by one lazily mounted host:
 * - spell menu (right-click / ⌘; on a misspelling),
 * - "Choose file…" quick fix (project files of the missing file's kind),
 * - diagnostics list for the status bar counter (`setDiagnosticsUi`).
 */
import { createMemo, createSignal, Show, type JSX } from "solid-js";
import { render } from "solid-js/web";
import { MenuPopover, type MenuEntry } from "~/components/Menu";
import { call, commands, type DiagnosticDto, type ProjectFile } from "~/ipc/client";
import { t } from "~/i18n";
import { editorNav, setDiagnosticsUi } from "../seams";
import { writeSession } from "../session";
import { replacePathLiteral, setChooseFileHandler, type FixHost } from "./diagnostics/fixes";
import { acceptWord, replaceWord, setSpellMenuOpener, type SpellMenuRequest } from "./spell/extension";
import s from "./overlays.module.css";

type Anchor = { x: number; y: number; width: number; height: number };

const [spell, setSpell] = createSignal<(SpellMenuRequest & { suggestions: string[] }) | null>(null);
const [choose, setChoose] = createSignal<{ host: FixHost; missing: string; anchor: Anchor } | null>(null);
const [list, setList] = createSignal<{ anchor: HTMLElement; projectId: string } | null>(null);

// ── Spell ────────────────────────────────────────────────────────────────────

let spellSeq = 0;
export async function openSpellMenu(req: SpellMenuRequest) {
  mountHost();
  const seq = ++spellSeq;
  const r = await call(commands.spellSuggest(req.ctx.projectId, req.hit.word));
  if (seq !== spellSeq) return;
  setSpell({ ...req, suggestions: r.ok ? r.data.slice(0, 5) : [] });
}

export function spellMenuItems(suggestions: readonly string[]): MenuEntry[] {
  const items: MenuEntry[] = suggestions.length
    ? suggestions.map((w, i) => ({ id: `s:${i}`, label: w }))
    : [{ id: "none", label: t("write.intel.noGuesses"), disabled: true }];
  return [
    ...items,
    { kind: "separator" },
    { id: "add", label: t("write.intel.addToDictionary") },
    { id: "ignore", label: t("write.intel.ignore") },
  ];
}

/** Run a spell menu choice (exported for tests). */
export async function runSpellChoice(req: SpellMenuRequest & { suggestions: string[] }, id: string) {
  const { view, ctx, hit } = req;
  if (id.startsWith("s:")) replaceWord(view, hit, req.suggestions[Number(id.slice(2))]!);
  else if (id === "add" || id === "ignore") await acceptWord(view, ctx, hit.word, id);
  view.focus();
}

// ── Choose file ──────────────────────────────────────────────────────────────

const EXT_KIND: Record<string, ProjectFile["kind"]> = {
  typ: "typ",
  bib: "bib",
  png: "image",
  jpg: "image",
  jpeg: "image",
  gif: "image",
  svg: "image",
  webp: "image",
  pdf: "image",
};

/** Project files that could replace `missing` (same kind, nearest name first). */
export function candidateFiles(files: readonly ProjectFile[], missing: string): ProjectFile[] {
  const ext = missing.split(".").pop()?.toLowerCase() ?? "";
  const kind = EXT_KIND[ext];
  const base = missing.split("/").pop()?.toLowerCase() ?? "";
  return files
    .filter((f) => (kind ? f.kind === kind : true) && f.path !== missing)
    .sort((a, b) => score(b.path, base) - score(a.path, base) || a.path.localeCompare(b.path));
}

function score(path: string, base: string): number {
  const name = path.split("/").pop()!.toLowerCase();
  let n = 0;
  while (n < name.length && n < base.length && name[n] === base[n]) n++;
  return n;
}

function openChooseFile(host: FixHost, missing: string) {
  mountHost();
  const rect = host.anchor?.();
  const anchor = rect
    ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
    : { x: 200, y: 200, width: 0, height: 0 };
  setChoose({ host, missing, anchor });
}

// ── Diagnostics list ─────────────────────────────────────────────────────────

export function diagnosticItems(diags: readonly DiagnosticDto[]): MenuEntry[] {
  if (!diags.length) return [{ id: "none", label: t("write.intel.noProblems"), disabled: true }];
  const sorted = [...diags].sort(
    (a, b) =>
      Number(b.severity === "error") - Number(a.severity === "error") ||
      (a.path ?? "").localeCompare(b.path ?? "") ||
      a.line - b.line,
  );
  return sorted.map((d) => ({
    id: d.id,
    label: d.title,
    subtitle: d.path ? `${d.path} · line ${d.line}` : t("write.group.outsideProject"),
    icon: <span class={d.severity === "error" ? s.dotError : s.dotWarning} />,
    disabled: !d.path,
  }));
}

export function jumpToDiagnostic(d: DiagnosticDto) {
  if (!d.path) return;
  void editorNav.open({ path: d.path, offset: d.from, center: true, flash: true });
}

// ── Host ─────────────────────────────────────────────────────────────────────

function Host(): JSX.Element {
  const listDiags = createMemo(() => {
    const l = list();
    return l ? writeSession(l.projectId).diagnostics() : [];
  });
  const chooseItems = createMemo((): MenuEntry[] => {
    const c = choose();
    if (!c) return [];
    const files = candidateFiles(writeSession(c.host.projectId).info()?.files ?? [], c.missing);
    return files.length
      ? files.map((f) => ({ id: f.path, label: f.path }))
      : [{ id: "none", label: t("write.intel.noFiles"), disabled: true }];
  });
  const closeSpell = () => {
    const r = spell();
    setSpell(null);
    r?.view.focus();
  };
  const closeChoose = () => {
    const c = choose();
    setChoose(null);
    c?.host.view.focus();
  };

  return (
    <>
      <Show when={spell()}>
        {(r) => (
          <MenuPopover
            open
            onClose={closeSpell}
            anchor={r().anchor}
            placement="bottom-start"
            width={240}
            label={`Spelling: ${r().hit.word}`}
            items={spellMenuItems(r().suggestions)}
            onSelect={(id) => void runSpellChoice(r(), id)}
          />
        )}
      </Show>
      <Show when={choose()}>
        {(c) => (
          <MenuPopover
            open
            onClose={closeChoose}
            anchor={c().anchor}
            placement="bottom-start"
            width={320}
            filterable
            label={t("write.intel.chooseFile")}
            items={chooseItems()}
            onSelect={(id) => {
              const h = c().host;
              replacePathLiteral(h.view, h.range, h.path, id);
            }}
          />
        )}
      </Show>
      <Show when={list()}>
        {(l) => (
          <MenuPopover
            open
            onClose={() => setList(null)}
            anchor={l().anchor}
            placement="top-start"
            width={380}
            label={t("write.intel.problems")}
            items={diagnosticItems(listDiags())}
            onSelect={(id) => {
              const d = listDiags().find((x) => x.id === id);
              if (d) jumpToDiagnostic(d);
            }}
          />
        )}
      </Show>
    </>
  );
}

let mounted = false;
function mountHost() {
  if (mounted || typeof document === "undefined") return;
  mounted = true;
  render(() => <Host />, document.createElement("div"));
}

/** Wire the menus into the seams (called once from `intel/index.ts`). */
export function installIntelOverlays() {
  setSpellMenuOpener((r) => void openSpellMenu(r));
  setChooseFileHandler(openChooseFile);
  setDiagnosticsUi({
    openList: (anchor, projectId) => {
      mountHost();
      setList((cur) => (cur && cur.anchor === anchor ? null : { anchor, projectId }));
    },
  });
}
