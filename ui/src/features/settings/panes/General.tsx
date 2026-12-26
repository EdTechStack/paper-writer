/**
 * Settings › General (Issue 1 §7.5): default project location, open last
 * project on launch, launch quote, UI language (English only in v1), app icon
 * (Issue 6c) and "Reset onboarding". Every change is optimistic with rollback + inline error.
 */
import { createResource, createSignal, Show } from "solid-js";
import { Button, Select, Toggle } from "~/components";
import { inTauri } from "~/ipc/client";
import { cloudService, defaultFolder } from "~/lib/paths";
import { settings as settingsSlot } from "~/shell/slots";
import { router } from "~/shell/router";
import { SRow, SSection } from "../SettingsSearch";
import { AppIconPicker } from "../AppIconPicker";
import { UpdatesSection } from "./Updates";
import { errorText, patchGeneral, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";

/** `/tmp/lena/Thesis` → `~/Thesis`. */
export function tildify(path: string, home: string | undefined): string {
  if (!home) return path;
  const h = home.replace(/\/+$/, "");
  return path === h ? "~" : path.startsWith(`${h}/`) ? `~${path.slice(h.length)}` : path;
}

async function pickFolder(): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false, title: "Default location for new projects" });
  return typeof picked === "string" ? picked : null;
}

export function GeneralPane() {
  const [home] = createResource(async () => {
    if (!inTauri) return undefined;
    const { homeDir } = await import("@tauri-apps/api/path");
    return homeDir().catch(() => undefined);
  });
  const general = () => settingsDoc().general ?? {};
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((e) => ({ ...e, [key]: msg }));

  const change = (key: string, patch: Parameters<typeof patchGeneral>[0]) => {
    setError(key, null);
    return updateSettings(patchGeneral(patch), (e) => setError(key, errorText(e)));
  };

  const location = () => {
    const l = general().default_project_location;
    return l ? tildify(l, home()) : defaultFolder();
  };

  const cloud = () => cloudService(general().default_project_location ?? "");

  const chooseLocation = async () => {
    const path = await pickFolder();
    if (path) void change("location", { default_project_location: path });
  };

  const [resetting, setResetting] = createSignal(false);
  const resetOnboarding = async () => {
    setError("onboarding", null);
    setResetting(true);
    const r = await updateSettings(
      (doc) => ({ ...doc, onboarding: { ...doc.onboarding, done: false, step: null } }),
      (e) => setError("onboarding", errorText(e)),
    );
    setResetting(false);
    if (!r.ok) return;
    // Cleaner than "applies on next launch": start the walkthrough right away.
    settingsSlot.close();
    router.reset({ kind: "onboarding", step: "welcome" });
  };

  return (
    <>
      <UpdatesSection />
      <SSection title={t("shell.settings.general.projects")}>
        <SRow
          title={t("shell.settings.general.location")}
          subtitle={cloud() ? t("shell.settings.general.cloudHint", { service: cloud()! }) : `New projects are created in ${location()}.`}
          keywords="folder directory path where save"
          error={errors().location}
          control={
            <div class={s.controls}>
              <Show when={general().default_project_location}>
                <Button
                  variant="link"
                  tone="muted"
                  onClick={() => void change("location", { default_project_location: null })}
                >
                  {t("shell.settings.general.useDefault", { folder: defaultFolder() })}
                </Button>
              </Show>
              <Button variant="link" onClick={() => void chooseLocation()}>
                {t("shell.settings.choose")}
              </Button>
            </div>
          }
        />
        <SRow
          title={t("shell.settings.general.openLast")}
          subtitle="Otherwise Paper Writer starts on All Projects."
          keywords="startup reopen restore"
          error={errors().openLast}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.general.openLast")}
              checked={general().open_last_project_on_launch ?? true}
              onChange={(v) => void change("openLast", { open_last_project_on_launch: v })}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.general.appearance")}>
        <SRow
          title={t("shell.settings.general.quote")}
          subtitle="A short quote while a large project opens."
          keywords="splash startup loading"
          error={errors().quote}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.general.quote")}
              checked={general().show_launch_quote ?? true}
              onChange={(v) => void change("quote", { show_launch_quote: v })}
            />
          }
        />
        <SRow
          title={t("shell.settings.general.language")}
          subtitle="More languages are on the way. Paper Writer is English only for now."
          keywords="locale interface ui english deutsch"
          control={
            <Select
              label={t("shell.settings.general.language")}
              disabled
              value={general().ui_language || "en"}
              options={[{ value: general().ui_language || "en", label: t("shell.settings.general.languageEnglish") }]}
              onChange={() => {}}
            />
          }
        />
        <SRow
          title={t("shell.settings.general.appIcon")}
          subtitle={t("shell.settings.general.appIconSubtitle")}
          keywords="icon dock app logo switcher dark light ink hyperlink graphite vellum"
          rowClass={s.blockRow}
          error={errors().appIcon}
          detail={
            <AppIconPicker
              label={t("shell.settings.general.appIcon")}
              value={general().app_icon ?? "automatic"}
              onChange={(icon) => void change("appIcon", { app_icon: icon })}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.general.onboarding")}>
        <SRow
          title={t("shell.settings.general.reset")}
          subtitle="Walk through the welcome steps again. Projects and settings stay as they are."
          keywords="welcome tutorial setup intro first run"
          error={errors().onboarding}
          control={
            <Button variant="link" loading={resetting()} onClick={() => void resetOnboarding()}>
              {t("shell.settings.general.startAgain")}
            </Button>
          }
        />
      </SSection>
    </>
  );
}
