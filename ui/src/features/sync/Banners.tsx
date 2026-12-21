/**
 * In-manuscript banner (Issue 4): 05D "This chapter was also changed on
 * another device". Mounted below the document bar by the Manuscript view.
 */
import { createEffect, createSignal, Show } from "solid-js";
import { Sync } from "~/design/icons";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { conflictBannerTitle } from "./model";
import { conflictsEntry, conflictsOf, loadConflicts, openConflictReview } from "./store";
import s from "./Banners.module.css";

export function SyncBanners(props: { projectId: string }) {
  return <ConflictBanner projectId={props.projectId} />;
}

// ── 05D ─────────────────────────────────────────────────────────────────────

function ConflictBanner(props: { projectId: string }) {
  const [dismissed, setDismissed] = createSignal(false);
  createEffect(() => {
    setDismissed(false);
    void loadConflicts(props.projectId);
  });
  const c = () => conflictsOf(props.projectId);
  useScreenReady(() => {
    const e = conflictsEntry(props.projectId);
    return !!e && !e.loading;
  });
  return (
    <Show when={!dismissed() && c() && c()!.files.length > 0 ? c()! : null}>
      {(conflicts) => (
        <div class={s.banner} data-kind="conflict" role="status">
          <span class={s.icon} data-kind="conflict">
            <Sync size={14} />
          </span>
          <span class={s.text}>{conflictBannerTitle(conflicts())}</span>
          <button type="button" class={s.pillButton} onClick={() => openConflictReview(props.projectId)}>
            {t("sync.banner.review")}
          </button>
        </div>
      )}
    </Show>
  );
}
