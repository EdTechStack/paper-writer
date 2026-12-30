/**
 * Settings › General › Updates (Issue 7, board 10A-update): one row whose text
 * and trailing control follow the updater state, plus the automatic-check
 * toggle. Never modal, no toast.
 */
import { createSignal, Match, Show, Switch } from "solid-js";
import { Button, Spinner, Toggle } from "~/components";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { openExternal } from "~/features/preview/platform";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, patchGeneral, settingsDoc, updateSettings } from "../store";
import { checkForUpdates, restartToUpdate, updaterStatus, versionLine } from "~/features/updates/store";
import s from "./Updates.module.css";

export function UpdatesSection() {
  useScreenReady(() => updaterStatus() !== null);
  const state = () => updaterStatus()?.state ?? null;
  const status = () => updaterStatus();

  const [autoError, setAutoError] = createSignal<string | null>(null);
  const setAuto = (on: boolean) => {
    setAutoError(null);
    void updateSettings(patchGeneral({ check_updates_automatically: on }), (e) => setAutoError(errorText(e)));
  };

  const mb = (bytes: number) => Math.round(bytes / (1024 * 1024));

  const busy = () => state()?.state === "checking" || state()?.state === "downloading";

  /** 0–1; the bar sits empty while the size is still unknown. */
  const downloadProgress = () => {
    const st = state();
    return st?.state === "downloading" ? (st.progress ?? 0) : 0;
  };

  const title = () => {
    const st = state();
    switch (st?.state) {
      case "ready":
      case "download":
        return t("shell.settings.updates.ready", { version: st.version });
      case "downloading":
        return t("shell.settings.updates.downloading", { version: st.version });
      case "checking":
        return t("shell.settings.updates.checking");
      case "error":
        return t("shell.settings.updates.error");
      default:
        return t("shell.settings.updates.upToDate");
    }
  };

  const detail = () => {
    const st = state();
    if (st?.state === "ready") return t("shell.settings.updates.readyHint");
    if (st?.state === "download") return t("shell.settings.updates.downloadHint");
    if (st?.state === "downloading")
      return st.downloaded != null && st.total != null
        ? t("shell.settings.updates.downloadingDetail", { done: mb(st.downloaded), total: mb(st.total) })
        : t("shell.settings.updates.downloadingUnknown");
    return status() ? versionLine(status()!) : "";
  };

  const subtitle = () => {
    const st = state();
    switch (st?.state) {
      case "ready":
        return `${title()} · ${t("shell.settings.updates.readyHint")}`;
      case "download":
        return `${title()} · ${t("shell.settings.updates.downloadHint")}`;
      case "downloading":
        return detail();
      case "checking":
      case "error":
        return title();
      default:
        return detail();
    }
  };

  return (
    <Show when={state()?.state !== "not_configured" && status()}>
      <SSection title={t("shell.settings.updates.section")}>
        <SRow
          title={t("shell.settings.updates.auto")}
          subtitle={subtitle()}
          keywords="update upgrade version release download install restart check automatic daily background"
          tone={state()?.state === "error" ? "danger" : undefined}
          error={autoError()}
          badge={
            <Switch>
              <Match when={state()?.state === "checking"}>
                <Spinner size={12} />
              </Match>
              <Match when={state()?.state === "ready" || state()?.state === "download"}>
                <span class={s.dot} aria-hidden="true" />
              </Match>
              <Match when={state()?.state === "error"}>
                <span class={`${s.dot} ${s.dotError}`} aria-hidden="true" />
              </Match>
            </Switch>
          }
          control={
            <div class={s.actions}>
              <Switch>
                <Match when={state()?.state === "ready"}>
                  <Button
                    variant="link"
                    onClick={() => {
                      const st = state();
                      if (st?.state === "ready" && st.notes_url) void openExternal(st.notes_url);
                    }}
                  >
                    {t("shell.settings.updates.whatsNew")}
                  </Button>
                  <Button variant="primary" onClick={() => void restartToUpdate()}>
                    {t("shell.settings.updates.restart")}
                  </Button>
                </Match>
                <Match when={state()?.state === "download"}>
                  <Button
                    variant="link"
                    onClick={() => {
                      const st = state();
                      if (st?.state === "download" && st.notes_url) void openExternal(st.notes_url);
                    }}
                  >
                    {t("shell.settings.updates.whatsNew")}
                  </Button>
                  <Button
                    variant="primary"
                    onClick={() => {
                      const st = state();
                      if (st?.state === "download" && st.notes_url) void openExternal(st.notes_url);
                    }}
                  >
                    {t("shell.settings.updates.download")}
                  </Button>
                </Match>
                <Match when={state()?.state === "downloading"}>
                  <div class={s.progress} aria-hidden="true">
                    <div class={s.fill} style={{ width: `${Math.round(downloadProgress() * 100)}%` }} />
                  </div>
                </Match>
                <Match when={state()?.state === "error"}>
                  <Button variant="secondary" onClick={() => void checkForUpdates()}>
                    {t("shell.settings.updates.retry")}
                  </Button>
                </Match>
                <Match when={true}>
                  <Button variant="secondary" disabled={busy()} onClick={() => void checkForUpdates()}>
                    {t("shell.settings.updates.checkNow")}
                  </Button>
                </Match>
              </Switch>
              <Toggle
                size="sm"
                label={t("shell.settings.updates.auto")}
                checked={settingsDoc().general?.check_updates_automatically ?? true}
                onChange={setAuto}
              />
            </div>
          }
        />
      </SSection>
    </Show>
  );
}
