/**
 * Recovery banners (Issue 5 §5, artboards 00L and 03L).
 *
 *   CrashBanner   projects home: "Paper Writer quit unexpectedly · Show log"
 *   RepairBanner  manuscript: "Your project settings were damaged. … · Show details"
 *
 * Mounted once by the shell (`Window`), which picks the variant from the route.
 */
import { createSignal, onMount, Show } from "solid-js";
import { Close, RestoreArrow, WarningTriangle } from "~/design/icons";
import { t } from "~/i18n";
import { router } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { now } from "~/shell/stores";
import { crashWhen } from "./format";
import { RepairDetailsSheet } from "./RepairDetailsSheet";
import {
  crashLoaded,
  crashReport,
  dismissCrashReport,
  dismissRepair,
  loadCrashReport,
  loadRepairs,
  repairsLoaded,
  repairsOf,
  showCrashLog,
} from "./store";
import s from "./Banners.module.css";

/** Mounted once by the shell: 00L on projects home, 03L on the manuscript. */
export function RecoveryBanners() {
  const route = () => router.current();
  const manuscript = () => {
    const r = route();
    return r.kind === "project" && r.view === "manuscript" ? r.projectId : null;
  };
  return (
    <>
      <Show when={route().kind === "home"}>
        <CrashBanner />
      </Show>
      <Show when={manuscript()}>{(projectId) => <RepairBanner projectId={projectId()} />}</Show>
    </>
  );
}

/** 00L: the newest pending crash report, dismissed for good. */
export function CrashBanner() {
  onMount(() => void loadCrashReport());
  useScreenReady(crashLoaded);
  return (
    <Show when={crashReport()}>
      {(report) => (
        <div class={`${s.banner} ${s.projects}`} role="status">
          <span class={s.icon}>
            <WarningTriangle size={16} />
          </span>
          <span class={s.text}>{t("recovery.crash.title")}</span>
          <span class={s.dot} aria-hidden="true">
            ·
          </span>
          <button type="button" class={s.link} onClick={showCrashLog}>
            {t("recovery.crash.showLog")}
          </button>
          <span class={s.spacer} />
          <span class={s.time}>{crashWhen(report().at, now())}</span>
          <button
            type="button"
            class={s.dismiss}
            aria-label={t("recovery.crash.dismiss")}
            title={t("recovery.crash.dismiss")}
            onClick={() => void dismissCrashReport()}
          >
            <Close size={12} />
          </button>
        </div>
      )}
    </Show>
  );
}

/** 03L: the first open repair of the project (manifest repair), with its sheet. */
export function RepairBanner(props: { projectId: string }) {
  const [details, setDetails] = createSignal(false);
  onMount(() => void loadRepairs(props.projectId));
  useScreenReady(() => repairsLoaded(props.projectId));
  const note = () => repairsOf(props.projectId).find((n) => n.kind === "manifest");
  return (
    <Show when={note()}>
      {(repair) => (
        <>
          <div class={`${s.banner} ${s.write}`} role="status">
            <span class={s.icon}>
              <RestoreArrow size={16} />
            </span>
            <span class={s.text}>{t("recovery.repair.message")}</span>
            <span class={s.dot} aria-hidden="true">
              ·
            </span>
            <button type="button" class={s.link} onClick={() => setDetails(true)}>
              {t("recovery.repair.showDetails")}
            </button>
            <span class={s.spacer} />
            <button
              type="button"
              class={s.dismiss}
              aria-label={t("recovery.repair.dismiss")}
              title={t("recovery.repair.dismiss")}
              onClick={() => void dismissRepair(props.projectId, repair().id)}
            >
              <Close size={12} />
            </button>
          </div>
          <RepairDetailsSheet
            open={details()}
            onClose={() => setDetails(false)}
            projectId={props.projectId}
            note={repair()}
          />
        </>
      )}
    </Show>
  );
}
