/**
 * 00N-tex Set up LaTeX project (06b): the one sheet every existing LaTeX
 * folder goes through — folder import, GitHub clone and Overleaf import; also
 * opened when a project that used to open read-only is opened.
 */
import { createSignal, For, onMount, Show } from "solid-js";
import { Button, Eyebrow, Select, Sheet } from "~/components";
import {
  call,
  commands,
  type AdoptParams,
  type BibTool,
  type CompilerReason,
  type LatexCompiler,
  type ProjectKind,
} from "~/ipc/client";
import { t } from "~/i18n";
import { ARIA_MOD } from "~/shell/keyboardMap";
import { adoptRequest, openAdoptSheet, type AdoptRequest } from "./request";
import { applyAdopt, cancelAdopt, discardOverleaf } from "./flow";
import {
  adoptSummary,
  ALL_KINDS,
  BIB_LABEL,
  BIB_TOOLS,
  COMPILER_LABEL,
  COMPILERS,
  compilerHint,
  bibHint,
  kindLabel,
  mainFileOptions,
} from "./format";
import { pickFolder } from "~/features/projects/actions";
import s from "./AdoptSheet.module.css";

/** `Set Up` is running: closing now would discard a folder that is being written. */
const [applying, setApplying] = createSignal(false);

/** Always mounted (`registerOverlay("adopt-project")`). */
export function AdoptSheetHost() {
  return (
    <Sheet
      open={adoptRequest() !== null}
      onClose={() => {
        const req = adoptRequest();
        if (req && !applying()) cancelAdopt(req);
      }}
      width={680}
      labelledBy="adopt-title"
      class={s.sheet}
    >
      <Show when={adoptRequest()} keyed>
        {(req) => <Body req={req} />}
      </Show>
    </Sheet>
  );
}

function Body(props: { req: AdoptRequest }) {
  const d = () => props.req.detection;
  const candidates = () => (props.req.noMain ? [] : d().main_candidates);
  const [title, setTitle] = createSignal(d().title);
  const [kind, setKind] = createSignal<ProjectKind>(d().kind);
  const [main, setMain] = createSignal<string | null>(d().main ?? candidates()[0] ?? null);
  const [compiler, setCompiler] = createSignal<LatexCompiler>(d().compiler);
  const [bibliography, setBibliography] = createSignal<BibTool>(d().bibliography);
  const [error, setError] = createSignal<string | null>(null);
  const busy = applying;
  const setBusy = setApplying;
  const [checking, setChecking] = createSignal(false);
  let bodyEl: HTMLDivElement | undefined;

  const missingMain = () => candidates().length === 0;
  const canApply = () => !busy() && !checking() && !missingMain() && title().trim().length > 0 && !!main();

  const submit = async () => {
    if (!canApply()) return;
    setError(null);
    setBusy(true);
    const params: AdoptParams = {
      path: d().path,
      title: title().trim(),
      kind: kind(),
      main: main()!,
      compiler: compiler(),
      bibliography: bibliography(),
    };
    const r = await applyAdopt(params);
    setBusy(false);
    if (!r.ok) setError(r.message ?? "Couldn’t set up the project.");
  };

  // 00N-tex-mains: the side frame shows the Main file pop-up open.
  onMount(() => {
    if (!props.req.openMainSelect) return;
    requestAnimationFrame(() => {
      bodyEl?.querySelector<HTMLButtonElement>('button[aria-label^="Main file"]')?.click();
    });
  });

  /** "Choose Another Folder…": detect the picked folder and swap the sheet over. */
  const chooseFolder = async () => {
    const path = await pickFolder("Choose LaTeX folder");
    if (!path) return;
    setError(null);
    setChecking(true);
    const r = await call(commands.adoptDetect(path));
    setChecking(false);
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    if (!r.data) {
      setError(t("shell.adopt.noMain"));
      return;
    }
    // A previous Overleaf copy is no longer the folder being set up.
    if (props.req.discardPath && props.req.discardPath !== r.data.path) discardOverleaf(props.req.discardPath);
    openAdoptSheet({
      detection: r.data,
      discardPath: props.req.discardPath === r.data.path ? props.req.discardPath : null,
    });
  };

  return (
    <div ref={bodyEl} class={s.body}>
      <header class={s.header}>
        <Eyebrow variant="sheet" id="adopt-title" as="h2" class={s.eyebrow}>
          {t("shell.adopt.eyebrow")}
        </Eyebrow>
        <div class={s.path}>
          <svg width="14" height="14" viewBox="0 0 20 20" aria-hidden="true" class={s.folder}>
            <path
              d="M2.5 6.2c0-1 .8-1.7 1.7-1.7h3.4l1.8 1.8h6.4c1 0 1.7.8 1.7 1.7v6.8c0 1-.8 1.7-1.7 1.7H4.2c-1 0-1.7-.8-1.7-1.7V6.2z"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linejoin="round"
            />
          </svg>
          <span class={s.pathText} title={d().path}>
            {d().path_display}
          </span>
        </div>
      </header>

      <section class={s.titleSection}>
        <label class={s.prompt} for="adopt-title-input">
          {t("shell.adopt.titlePrompt")}
        </label>
        <input
          id="adopt-title-input"
          class={s.titleInput}
          value={title()}
          onInput={(e) => setTitle(e.currentTarget.value)}
          spellcheck={false}
          autocomplete="off"
          data-autofocus
        />
        <div class={s.hint}>{t("shell.adopt.titleHint")}</div>
      </section>

      <section class={s.section}>
        <div class={s.prompt} id="adopt-kind">
          {t("shell.adopt.kindPrompt")}
        </div>
        <div class={s.kinds} role="radiogroup" aria-labelledby="adopt-kind">
          <For each={ALL_KINDS}>
            {(k) => (
              <button
                type="button"
                role="radio"
                aria-checked={kind() === k}
                tabIndex={kind() === k ? 0 : -1}
                class={s.kind}
                classList={{ [s.kindSelected!]: kind() === k }}
                onClick={() => setKind(k)}
              >
                <Show when={kind() === k}>
                  <span class={s.kindDot} aria-hidden="true" />
                </Show>
                <span>{kindLabel(k)}</span>
              </button>
            )}
          </For>
        </div>
        <div class={s.hint}>{t("shell.adopt.kindHint")}</div>
      </section>

      <section class={s.build}>
        <div class={s.buildHead}>
          <div class={s.prompt}>{t("shell.adopt.howItBuilds")}</div>
          <div class={s.buildNote}>{t("shell.adopt.foundInFiles")}</div>
        </div>

        <div class={s.row}>
          <div class={s.rowLabel}>{t("shell.adopt.mainFile")}</div>
          <Show
            when={!missingMain()}
            fallback={
              <div class={s.mainError}>
                <div class={s.mainErrorText} role="alert">
                  {t("shell.adopt.noMain")}
                </div>
                <div class={s.mainErrorHint}>
                  {t("shell.adopt.pickFolder")}{" "}
                  <button type="button" class={s.link} onClick={() => void chooseFolder()} disabled={checking()}>
                    {t("shell.adopt.chooseAnother")}
                  </button>
                </div>
              </div>
            }
          >
            <div class={s.rowValue}>
              <Show
                when={candidates().length > 1}
                fallback={<span class={s.mono}>{main()}</span>}
              >
                <Select
                  label={t("shell.adopt.mainFile")}
                  variant="popup"
                  mono
                  class={s.buildSelect}
                  menuWidth={280}
                  value={main() ?? candidates()[0]!}
                  options={mainFileOptions(d()).map((o) => ({
                    value: o.value,
                    label: o.label,
                    trailing: o.trailing ? <span class={s.optionTrailing}>{o.trailing}</span> : undefined,
                  }))}
                  onChange={(v) => setMain(v)}
                />
              </Show>
            </div>
          </Show>
        </div>

        <div class={s.row}>
          <div class={s.rowLabel}>{t("shell.adopt.compiler")}</div>
          <div class={s.rowHint}>
            {compilerHintNode(d().compiler_reason)}
          </div>
          <Select
            label={t("shell.adopt.compiler")}
            variant="popup"
            class={s.buildSelect}
            menuWidth={180}
            value={compiler()}
            options={COMPILERS.map((c) => ({ value: c, label: COMPILER_LABEL[c] }))}
            onChange={(v) => setCompiler(v)}
          />
        </div>

        <div class={s.row} classList={{ [s.rowLast!]: true }}>
          <div class={s.rowLabel}>{t("shell.adopt.bibliography")}</div>
          <div class={s.rowHint}>{bibHintNode(d().bibliography)}</div>
          <Select
            label={t("shell.adopt.bibliography")}
            variant="popup"
            class={s.buildSelect}
            menuWidth={180}
            value={bibliography()}
            options={BIB_TOOLS.map((b) => ({ value: b, label: BIB_LABEL[b] }))}
            onChange={(v) => setBibliography(v)}
          />
        </div>
      </section>

      <Show when={!missingMain()}>
        <div class={s.summary}>
          <svg width="16" height="16" viewBox="0 0 20 20" aria-hidden="true" class={s.check}>
            <circle cx="10" cy="10" r="7.5" fill="none" stroke="currentColor" stroke-width="1.5" />
            <path d="M6.8 10.2l2.2 2.2 4.2-4.6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <div class={s.summaryText}>{adoptSummary(d())}</div>
        </div>
      </Show>

      <footer class={s.footer}>
        <div class={s.footNote}>
          <Show when={error()} fallback={t("shell.adopt.filesStay")}>
            <span class={s.error} role="alert">
              {error()}
            </span>
          </Show>
        </div>
        <Button variant="secondary" size={30} onClick={() => cancelAdopt(props.req)} disabled={busy()}>
          {t("shell.adopt.cancel")}
        </Button>
        <Button size={30} loading={busy()} disabled={!canApply()} onClick={() => void submit()} aria-keyshortcuts={`${ARIA_MOD}+Enter`}>
          {t("shell.adopt.setUp")}
        </Button>
      </footer>
    </div>
  );
}

function compilerHintNode(reason: CompilerReason) {
  if (reason === "magic-comment") {
    return (
      <>
        {t("shell.adopt.detectedFrom")} <span class={s.code}>% !TEX program</span>
      </>
    );
  }
  if (reason === "fontspec") {
    return (
      <>
        {t("shell.adopt.detectedFrom")} <span class={s.code}>fontspec</span>
      </>
    );
  }
  return <>{compilerHint("default")}</>;
}

function bibHintNode(tool: BibTool) {
  if (tool === "biber") {
    return (
      <>
        {t("shell.adopt.detectedFrom")} <span class={s.code}>biblatex</span>
      </>
    );
  }
  if (tool === "bibtex") {
    return (
      <>
        {t("shell.adopt.detectedFrom")} <span class={s.code}>\\bibliography</span>
      </>
    );
  }
  return <>{bibHint("none")}</>;
}
