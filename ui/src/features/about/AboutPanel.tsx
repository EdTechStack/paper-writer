/**
 * The About card (13A). Presentational: the native window and the deep-link
 * stage render the same component. In the native window the title bar is native
 * (no drawn dots); the stage draws the three dots like the board.
 */
import { Show } from "solid-js";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { isMac } from "~/lib/platform";
import { CaptionDrawing } from "~/shell/CaptionButtons";
import type { AboutInfo } from "~/ipc/client";
import { appIconSrc } from "~/features/settings/appIcon";
import { openExternal } from "~/features/preview/platform";
import s from "./About.module.css";

export type AboutPanelProps = {
  info: AboutInfo;
  /** Deep-link stage: rounded card + drawn traffic lights. */
  stage?: boolean;
  onAcknowledgements: () => void;
};

/** `0.9.0-rc.1` → `0.9.0 (rc.1)` (the board's "Version 0.9.0 (rc.1)"). */
export function displayVersion(version: string): string {
  const m = /^(\d+\.\d+\.\d+)-(.+)$/.exec(version);
  return m ? `${m[1]} (${m[2]})` : version;
}

export function AboutPanel(props: AboutPanelProps) {
  const engineLine = () => {
    const typst = () =>
      props.info.typst_version
        ? t("about.typst", { version: props.info.typst_version })
        : t("about.typstMissing");
    const tex = () => props.info.tex_version ?? t("about.texMissing");
    return { typst: typst(), tex: tex() };
  };
  return (
    <div class={cx(s.card, props.stage ? s.stage : s.framed)} data-tauri-drag-region={isMac ? undefined : ""}>
      <div class={s.lights} aria-hidden="true">
        <Show when={props.stage && isMac}>
          <span class={cx(s.light, s.close)} />
          <span class={cx(s.light, s.disabled)} />
          <span class={cx(s.light, s.disabled)} />
        </Show>
      </div>
      <Show when={props.stage && !isMac}>
        <CaptionDrawing closeOnly />
      </Show>
      <img class={s.icon} src={appIconSrc()} alt="" width={96} height={96} draggable={false} />
      <div class={s.titleBlock}>
        <h1 class={s.name}>{props.info.name}</h1>
        <div class={s.version}>{t("about.version", { version: displayVersion(props.info.version) })}</div>
      </div>
      <div class={s.engines}>
        <span>{engineLine().typst}</span>
        <span class={s.dot} aria-hidden="true">
          ·
        </span>
        <span>{engineLine().tex}</span>
      </div>
      <div class={s.links}>
        <button type="button" class={s.link} onClick={() => void openExternal(props.info.website_url)}>
          {t("about.website")}
        </button>
        <button type="button" class={s.link} onClick={() => void openExternal(props.info.repo_url)}>
          {t("about.github")}
        </button>
        <button type="button" class={s.link} onClick={props.onAcknowledgements}>
          {t("about.acknowledgements")}
        </button>
      </div>
      <div class={s.free}>{t("about.free", { license: t("about.licenseDual") })}</div>
    </div>
  );
}
