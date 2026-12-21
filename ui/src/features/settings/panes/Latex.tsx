/**
 * Settings › LaTeX (10A-latex, Issue 6 §3.1): managed TeX Live vs. an own
 * installation, disk use, automatic package installs, the build log and
 * Remove. Refused removes explain which project still pins the managed TeX.
 */
import { Channel } from "@tauri-apps/api/core";
import { createResource, createSignal, Show } from "solid-js";
import { Button, Radio, Spinner, Toggle } from "~/components";
import { call, commands, inTauri, type InstallProgress, type LatexStatus, type ProjectSummary } from "~/ipc/client";
import { router } from "~/shell/router";
import { projects } from "~/shell/stores";
import { SRow, SSection } from "../SettingsSearch";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import l from "./Latex.module.css";

/** Managed row label: the design says "Managed TeX Live 2026". */
export function managedLabel(status: LatexStatus | undefined): string {
  const label = status?.managed?.label ?? "TeX Live 2026";
  return label.startsWith("Managed ") ? label : `Managed ${label}`;
}

export function formatSize(bytes: number | null | undefined): string {
  if (bytes == null) return "";
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  if (bytes >= 1_000_000) return `${Math.round(bytes / 1_000_000)} MB`;
  return `${Math.max(1, Math.round(bytes / 1000))} KB`;
}

/** The project whose build log "Show Build Log" reveals: the open one, else the first LaTeX project. */
export function logProject(status: LatexStatus | undefined): ProjectSummary | undefined {
  const r = router.current();
  if (r.kind === "project" || r.kind === "reader") {
    const open = projects.list.find((p) => p.id === r.projectId);
    if (open?.engine === "latex") return open;
  }
  const pinned = status?.pinned_by[0];
  return projects.list.find((p) => p.engine === "latex" && (!pinned || p.title === pinned)) ?? projects.list.find((p) => p.engine === "latex");
}

export function LatexPane() {
  const [status, { mutate, refetch }] = createResource(async () => {
    const r = await call(commands.latexStatus());
    return r.ok ? r.data : undefined;
  });
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal<string | null>(null);
  const [installing, setInstalling] = createSignal<{ bytes: number; total: number } | null>(null);
  const [removeOpen, setRemoveOpen] = createSignal(false);
  const [removing, setRemoving] = createSignal(false);

  const apply = (next: LatexStatus) => {
    setError(null);
    mutate(next);
    void refetch();
  };
  const fail = (e: { message: string; detail?: string | null }) =>
    setError(e.detail ? `${e.message} · ${e.detail}` : e.message);

  const useManaged = async () => {
    setBusy("managed");
    const r = await call(commands.latexUseSystem(null));
    setBusy(null);
    if (r.ok) apply(r.data);
    else fail(r.error);
  };

  const chooseFolder = async () => {
    if (!inTauri) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false, title: t("shell.settings.latex.chooseFolder") });
    if (typeof picked !== "string") return;
    setBusy("folder");
    const r = await call(commands.latexUseSystem(picked));
    setBusy(null);
    if (r.ok) apply(r.data);
    else setError(t("shell.settings.latex.noLatexInFolder"));
  };

  const install = async () => {
    setError(null);
    setInstalling({ bytes: 0, total: 0 });
    const channel = new Channel<InstallProgress>();
    channel.onmessage = (p) => {
      if (p.state.phase === "downloading") setInstalling({ bytes: p.state.bytes, total: p.state.total });
    };
    const r = await call(commands.componentsInstall(["tex"], channel));
    setInstalling(null);
    if (!r.ok) fail(r.error);
    else void refetch();
  };

  const setAutoInstall = async (on: boolean) => {
    setBusy("auto");
    const r = await call(commands.latexSetAutoInstall(on));
    setBusy(null);
    if (r.ok) apply(r.data);
    else fail(r.error);
  };

  const revealLog = async () => {
    const p = logProject(status());
    if (!p) return;
    const r = await call(commands.latexRevealLog(p.id));
    if (!r.ok) fail(r.error);
  };

  const remove = async () => {
    setRemoving(true);
    const r = await call(commands.latexRemove());
    setRemoving(false);
    setRemoveOpen(false);
    if (r.ok) apply(r.data);
    else fail(r.error);
  };

  const own = () => !!status()?.use_system;
  const managed = () => status()?.managed ?? null;
  const ownDist = () => status()?.system.find((d) => d.path === status()?.use_system);
  const ownSubtitle = () => {
    if (own()) {
      const d = ownDist();
      return d ? `${d.label} · ${d.path}` : (status()?.use_system ?? "");
    }
    const found = status()?.system[0];
    return found
      ? `${t("shell.settings.latex.found", { label: found.label })} · ${found.path}`
      : t("shell.settings.latex.noneFound");
  };
  const installSubtitle = () => {
    const i = installing();
    if (i) return i.total ? t("shell.settings.latex.installing", { bytes: formatSize(i.bytes), total: formatSize(i.total) }) : t("shell.settings.latex.startingInstall");
    const size = formatSize(status()?.download_bytes);
    return size ? t("shell.settings.latex.download", { size }) : t("shell.settings.latex.downloadUnknown");
  };
  const pinnedReason = () => {
    const pinned = status()?.pinned_by ?? [];
    if (!pinned.length) return null;
    return t("shell.settings.latex.removePinned", { titles: pinned.map((p) => `“${p}”`).join(", ") });
  };

  return (
    <>
      <SSection title={t("shell.settings.latex.distribution")}>
        <SRow
          title={managedLabel(status())}
          subtitle={managed() ? t("shell.settings.latex.managedHint") : installSubtitle()}
          keywords="tex live latex compiler managed distribution download install"
          leading={<Radio checked={!own()} />}
          control={
            <Show
              when={managed() || installing()}
              fallback={
                <Button variant="link" loading={!!installing()} onClick={() => void install()}>
                  {t("shell.settings.latex.install")}
                </Button>
              }
            >
              <span class={l.ok}>
                <Show when={installing()} fallback={t("shell.settings.latex.installed")}>
                  <Spinner size={11} tone="muted" />
                </Show>
              </span>
            </Show>
          }
        />
        <SRow
          title={t("shell.settings.latex.own")}
          subtitle={ownSubtitle()}
          keywords="system tex installation mactex texlive folder choose path"
          leading={<Radio checked={own()} />}
          control={
            <span class={s.controls}>
              <Show when={own()}>
                <Button variant="link" tone="muted" loading={busy() === "managed"} onClick={() => void useManaged()}>
                  {t("shell.settings.latex.useManaged")}
                </Button>
              </Show>
              <Button variant="secondary" loading={busy() === "folder"} onClick={() => void chooseFolder()}>
                {t("shell.settings.latex.chooseFolder")}
              </Button>
            </span>
          }
        />
      </SSection>

      <Show when={managed()}>
        <SSection title={t("shell.settings.latex.packages")}>
          <SRow
            title={t("shell.settings.latex.autoInstall")}
            subtitle={own() ? t("shell.settings.latex.ownPackages") : t("shell.settings.latex.autoInstallHint")}
            keywords="packages install missing automatic download tlmgr"
            error={error()}
            control={
              <Toggle
                size="sm"
                label={t("shell.settings.latex.autoInstall")}
                checked={!own() && !!status()?.auto_install}
                disabled={own() || busy() === "auto"}
                onChange={(on) => void setAutoInstall(on)}
              />
            }
          />
          <Show when={!own()}>
            <SRow
              title={t("shell.settings.latex.diskUse")}
              subtitle={t("shell.settings.latex.diskHint")}
              keywords="size space disk storage mb"
              control={<span class={l.value}>{formatSize(status()?.disk_bytes)}</span>}
            />
          </Show>
          <SRow
            title={t("shell.settings.latex.buildLog")}
            subtitle={t("shell.settings.latex.buildLogHint")}
            keywords="log output last build show reveal finder"
            control={
              <Button variant="secondary" disabled={!logProject(status())} onClick={() => void revealLog()}>
                {t("shell.settings.latex.showLog")}
              </Button>
            }
          />
        </SSection>
        <SSection title={t("shell.settings.latex.storage")}>
          <SRow
            title={t("shell.settings.latex.remove")}
            subtitle={pinnedReason() ?? t("shell.settings.latex.removeBody", { size: formatSize(status()?.disk_bytes) })}
            keywords="uninstall delete remove free space"
            control={
              <Button variant="secondary" tone="danger" disabled={!!pinnedReason()} onClick={() => setRemoveOpen(true)}>
                {t("shell.settings.latex.removeAction")}
              </Button>
            }
          />
        </SSection>
      </Show>

      <Show when={removeOpen()}>
        <div class={l.scrim} onClick={() => !removing() && setRemoveOpen(false)}>
          <div
            class={l.alert}
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="remove-latex-title"
            onClick={(e) => e.stopPropagation()}
          >
            <h2 id="remove-latex-title">{t("shell.settings.latex.removeTitle")}</h2>
            <p>{t("shell.settings.latex.removeBody", { size: formatSize(status()?.disk_bytes) })}</p>
            <div class={l.actions}>
              <Button variant="secondary" autofocus disabled={removing()} onClick={() => setRemoveOpen(false)}>
                {t("shell.settings.cancel")}
              </Button>
              <Button variant="primary" loading={removing()} onClick={() => void remove()}>
                {t("shell.settings.latex.removeConfirm")}
              </Button>
            </div>
          </div>
        </div>
      </Show>
    </>
  );
}
