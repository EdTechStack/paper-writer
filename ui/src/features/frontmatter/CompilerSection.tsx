/**
 * 04A-tex COMPILER section: compiler, bibliography tool, TeX Live version and
 * the shell-escape opt-in (off by default, native-style confirmation on).
 */
import { createEffect, createSignal, Show } from "solid-js";
import { Toggle } from "~/components";
import type { LatexCompiler, LatexSpec } from "~/ipc/client";
import { t } from "~/i18n";
import type { FormContext } from "./context";
import { RowLabel } from "./FieldRows";
import { RowSelect } from "./RowSelect";
import s from "./FieldRows.module.css";
import c from "./CompilerSection.module.css";
import { appIconSrc } from "~/features/settings/appIcon";

const [shellEscapeRequest, setShellEscapeRequest] = createSignal(false);
/** Deep link `04A-tex-shell-escape`: open the confirmation (after the form loads). */
export function requestShellEscapeConfirm() {
  setShellEscapeRequest(true);
}

export function compilerLabel(c: LatexCompiler): string {
  return c === "pdflatex"
    ? t("frontmatter.compilerPdfLatex")
    : c === "xelatex"
      ? t("frontmatter.compilerXeLatex")
      : t("frontmatter.compilerLuaLatex");
}

export function bibliographyLabel(b: LatexSpec["bibliography"]): string {
  return b === "bibtex" ? t("frontmatter.bibBibtex") : b === "none" ? t("frontmatter.bibNone") : t("frontmatter.bibBiber");
}

export function versionLabel(version: string): string {
  if (version === "system") return t("frontmatter.texSystem");
  return t("frontmatter.texVersion", { version: version.replace(/^tex-/, "") });
}

export function CompilerSection(props: { ctx: FormContext }) {
  const latex = () => props.ctx.store.form()?.latex ?? null;
  const spec = (): LatexSpec => latex()!.spec;
  const [alert, setAlert] = createSignal(false);
  let cancel!: HTMLButtonElement;
  const frozen = () => props.ctx.store.frozen();

  createEffect(() => {
    if (!alert()) return;
    queueMicrotask(() => cancel?.focus());
  });

  createEffect(() => {
    if (!shellEscapeRequest()) return;
    if (!latex()) return;
    setShellEscapeRequest(false);
    setAlert(true);
  });

  const change = (patch: Partial<LatexSpec>) => {
    const next = { ...spec(), ...patch };
    void props.ctx.store.setCompiler(next, latex()!.version);
  };

  const turnOn = () => {
    setAlert(false);
    change({ shell_escape: true });
  };

  return (
    <Show when={latex()}>
      <section class={s.section} style={{ "padding-top": "20px" }} aria-labelledby="fm-compiler">
        <div class={s.sectionHeader}>
          <h2 id="fm-compiler" class={s.eyebrow}>
            {t("frontmatter.compiler")}
          </h2>
          <span class={c.note}>{t("frontmatter.savedWithProject")}</span>
        </div>
        <div class={s.row}>
          <RowLabel icon="file" label={t("frontmatter.compilerLabel")} />
          <RowSelect
            label={t("frontmatter.compilerLabel")}
            value={compilerLabel(spec().compiler)}
            items={(["lualatex", "xelatex", "pdflatex"] as const).map((v) => ({
              id: v,
              label: compilerLabel(v),
              checked: v === spec().compiler,
            }))}
            disabled={frozen()}
            menuWidth={280}
            onSelect={(id) => change({ compiler: id as LatexCompiler })}
          />
        </div>
        <div class={s.row}>
          <RowLabel icon="book" label={t("frontmatter.bibliography")} />
          <RowSelect
            label={t("frontmatter.bibliography")}
            value={bibliographyLabel(spec().bibliography)}
            items={(["biber", "bibtex", "none"] as const).map((v) => ({
              id: v,
              label: bibliographyLabel(v),
              checked: v === (spec().bibliography ?? "biber"),
            }))}
            disabled={frozen()}
            menuWidth={240}
            onSelect={(id) => change({ bibliography: id as LatexSpec["bibliography"] })}
          />
        </div>
        <div class={s.row}>
          <RowLabel icon="cube" label={t("frontmatter.texLive")} />
          <RowSelect
            label={t("frontmatter.texLive")}
            value={versionLabel(latex()!.version)}
            items={latex()!.versions.map((v) => ({ id: v, label: versionLabel(v), checked: v === latex()!.version }))}
            disabled={frozen()}
            menuWidth={280}
            onSelect={(id) => void props.ctx.store.setCompiler(spec(), id)}
          />
        </div>
        <div class={c.toggleRow}>
          <div class={c.toggleText}>
            <span class={c.toggleTitle}>{t("frontmatter.allowShellEscape")}</span>
            <span class={c.toggleHint}>{t("frontmatter.shellEscapeHint")}</span>
          </div>
          <Toggle
            size="sm"
            label={t("frontmatter.allowShellEscape")}
            checked={!!spec().shell_escape}
            disabled={frozen()}
            onChange={(on) => (on ? setAlert(true) : change({ shell_escape: false }))}
          />
        </div>
      </section>

      <Show when={alert()}>
        <div class={c.scrim} onClick={() => setAlert(false)}>
          <div
            class={c.alert}
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="shell-escape-title"
            aria-describedby="shell-escape-body"
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => {
              if (e.key === "Escape" || e.key === "Enter") {
                e.preventDefault();
                setAlert(false);
              }
            }}
          >
            <img class={c.alertIcon} src={appIconSrc()} alt="" draggable={false} />
            <h2 id="shell-escape-title">{t("frontmatter.shellEscapeTitle")}</h2>
            <p id="shell-escape-body">{t("frontmatter.shellEscapeBody")}</p>
            <div class={c.actions}>
              <button type="button" class={c.turnOn} onClick={turnOn}>
                {t("frontmatter.shellEscapeTurnOn")}
              </button>
              <button type="button" class={c.cancel} ref={cancel} autofocus onClick={() => setAlert(false)}>
                {t("common.cancel")}
              </button>
            </div>
          </div>
        </div>
      </Show>
    </Show>
  );
}
