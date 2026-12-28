/**
 * Onboarding step 7 "Bring your papers" (Issue 3 §2.5, Paper 11P `Y1J-0`).
 * Zotero (auto-detected: "Found 214 items in Zotero · 6 collections", else
 * disabled "Zotero not found"), BibTeX file, Folder of PDFs. "Import" stages the
 * import (`import_run(project_id: None)` → `settings.onboarding.library_import`;
 * it runs into the first project created) and moves on immediately; the 11G
 * summary row reads `onboarding.library`. "Skip for now" moves on without one.
 */
import { createSignal, onMount, Show, type JSX } from "solid-js";
import { Pill, RadioGroup, type RadioOption } from "~/components";
import { CheckMeta, PaperClip, SearchMeta } from "~/design/icons";
import { call, commands, type ImportScan, type ImportSource } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { computer } from "~/lib/platform";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { BrowserCard } from "~/features/browser/BrowserCard";
import { isFixture, setOnboarding } from "../state";
import ui from "./shared.module.css";
import { t } from "~/i18n";
import s from "./BringYourPapers.module.css";

export type PapersSource = "zotero" | "bibtex" | "folder";

/** Design state for the 11P deep link (Lena's Zotero library). */
export const DEMO_ZOTERO: ImportScan = {
  source: { kind: "zotero", path: null },
  display_path: "~/Zotero/zotero.sqlite",
  items: 214,
  pdfs: 197,
  collections: Array.from({ length: 6 }, (_, i) => ({ id: String(i + 1), name: `Collection ${i + 1}`, count: 0, items: [] })),
  better_bibtex: true,
  annotations: 0,
};

const [fixtureScan, setFixtureScan] = createSignal<ImportScan | null>(null);
/** Deep links seed the detection result (no IPC in fixture mode). */
export { setFixtureScan as setFixtureZoteroScan };

/** "Found 214 items in Zotero · 6 collections". */
export function zoteroMeta(scan: ImportScan): string {
  const items = `Found ${scan.items.toLocaleString("en-US")} item${scan.items === 1 ? "" : "s"} in Zotero`;
  const n = scan.collections.length;
  return n ? `${items} · ${n} collection${n === 1 ? "" : "s"}` : items;
}

/** 11G summary source label. */
export const SOURCE_LABEL: Record<PapersSource, string> = {
  zotero: "Zotero",
  bibtex: "a BibTeX file",
  folder: "a PDF folder",
};

function meta(icon: JSX.Element, text: string, accent = false): JSX.Element {
  return (
    <span class={s.meta}>
      <span class={accent ? s.metaIconAccent : s.metaIcon}>{icon}</span>
      <span>{text}</span>
    </span>
  );
}

async function pick(kind: "bibtex" | "folder"): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open(
      kind === "folder"
        ? { directory: true, title: "Choose a folder of PDFs" }
        : { title: "Choose a BibTeX file", filters: [{ name: "BibTeX", extensions: ["bib"] }] },
    );
    return typeof r === "string" ? r : null;
  } catch {
    return null;
  }
}

export function BringYourPapers(props: StepProps) {
  const [zotero, setZotero] = createSignal<ImportScan | null>(isFixture() ? fixtureScan() : null);
  const [detected, setDetected] = createSignal(isFixture());
  const [choice, setChoice] = createSignal<PapersSource>(isFixture() && fixtureScan() ? "zotero" : "bibtex");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  useScreenReady(detected);

  onMount(async () => {
    if (isFixture()) return;
    const r = await call(commands.importDetectZotero());
    const scan = r.ok ? r.data : null;
    setZotero(scan);
    if (scan) setChoice("zotero");
    setDetected(true);
  });

  const options = (): RadioOption<PapersSource>[] => [
    {
      value: "zotero",
      title: "Zotero",
      badge: zotero() ? (
        <Pill tone="accent-outline" shape="pill">
          {t("shell.onboarding.papers.detected")}
        </Pill>
      ) : undefined,
      description: "Items, PDFs, collections and Better BibTeX cite keys come along.",
      extra: zotero()
        ? meta(<CheckMeta size={12} />, zoteroMeta(zotero()!), true)
        : meta(<SearchMeta size={12} />, detected() ? `Zotero not found on this ${computer}` : "Looking for Zotero…"),
      disabled: !zotero(),
    },
    {
      value: "bibtex",
      title: "BibTeX file",
      description: "A .bib file from JabRef, Overleaf or a colleague",
      extra: meta(<PaperClip size={12} />, "PDFs linked in the file are attached too"),
    },
    {
      value: "folder",
      title: "Folder of PDFs",
      description: "Metadata and cite keys are filled in automatically",
      extra: meta(<SearchMeta size={12} />, "Looked up on Crossref, arXiv and Semantic Scholar"),
    },
  ];

  const run = async () => {
    setError(null);
    const c = choice();
    if (isFixture()) {
      setOnboarding("library", { imported: zotero()?.items ?? 0, source: SOURCE_LABEL[c] });
      props.next();
      return;
    }
    let source: ImportSource;
    let items: number;
    if (c === "zotero") {
      const z = zotero();
      if (!z) return;
      source = z.source;
      items = z.items;
    } else {
      const path = await pick(c);
      if (!path) return;
      source = c === "bibtex" ? { kind: "bibtex", path } : { kind: "folder", path };
      setBusy(true);
      const scan = await call(commands.importScan(source));
      setBusy(false);
      if (!scan.ok) {
        setError(scan.error.message);
        return;
      }
      if (scan.data.items === 0) {
        setError(c === "folder" ? "No PDFs in that folder." : "No entries in that file.");
        return;
      }
      items = scan.data.items;
    }
    setBusy(true);
    const r = await call(
      commands.importRun(null, source, { collections: [], import_collections: true, import_annotations: true }),
    );
    setBusy(false);
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    setOnboarding("library", { imported: items, source: SOURCE_LABEL[c] });
    props.next();
  };

  const skip = () => {
    setOnboarding("library", null);
    props.next();
  };

  return (
    <StepLayout
      mark={40}
      compact
      title={t("shell.onboarding.papers.title")}
      subtitle={
        <>
          {t("shell.onboarding.papers.subtitleBefore")}
          <br />
          {t("shell.onboarding.papers.subtitleAfter")}
        </>
      }
      primary={{ label: "Import", loading: busy(), disabled: !detected(), onClick: () => void run() }}
      below={
        <div class={s.below}>
          <span class={ui.helper}>{t("shell.onboarding.papers.helper")}</span>
          <Show when={error()}>
            <span class={ui.error} role="alert">
              {error()}
            </span>
          </Show>
          <button type="button" class={`${ui.link} ${s.skip}`} onClick={skip}>
            {t("shell.onboarding.papers.skip")}
          </button>
        </div>
      }
    >
      <RadioGroup
        variant="card"
        label={t("shell.onboarding.papers.label")}
        options={options()}
        value={choice()}
        onChange={(v) => setChoice(v)}
        class={s.cards}
      />
      <BrowserCard />
    </StepLayout>
  );
}
