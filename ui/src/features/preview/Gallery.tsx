/** Dev deep-link gallery for the preview (see `screens.ts`). Renders over the shell with demo pages. */
import { onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { t } from "~/i18n";
import { previewNav, setCursorSync } from "~/features/write/seams";
import { setWriteSessionForTests } from "~/features/write/session";
import { now } from "~/shell/stores";
import type { PreviewOverlay } from "./api";
import { DEMO_BAR, demoPageText, demoSession, demoUrl } from "./demo";
import { PreviewPane, setPreviewDemo } from "./PreviewPane";
import type { GalleryKind } from "./screens";
import s from "./Gallery.module.css";

const TITLE_OVERLAY: PreviewOverlay[] = [{ page: 0, x_pt: 57, y_pt: 266, width_pt: 481, height_pt: 64, label: "Title" }];

export default function Gallery(props: { kind: GalleryKind }) {
  // eslint-disable-next-line solid/reactivity -- the gallery is keyed by kind (remounts on change)
  const stale = props.kind === "stale";
  const projectId = stale ? "demo-preview-stale" : "demo-preview";
  setPreviewDemo({ url: demoUrl, cursorBoxes: () => [DEMO_BAR], text: (_pid, page, hash) => demoPageText(page, hash) });
  setWriteSessionForTests(projectId, demoSession(projectId, { stale, builtAt: new Date(now().getTime() - 120_000).toISOString() }));
  // The parent's onMount runs before the panes' (which install previewNav): wait a tick.
  onMount(() =>
    setTimeout(() => {
      previewNav.revealPage(22);
      setCursorSync({ projectId, path: "chapters/03-retrieval.typ", offset: 1200 });
    }, 0),
  );
  onCleanup(() => {
    setPreviewDemo(null);
    setWriteSessionForTests(projectId, null);
  });

  return (
    <Portal>
      <div class={s.window}>
        <div class={s.pane}>
          <PreviewPane projectId={projectId} variant="pane" onPopOut={() => {}} />
        </div>
        <Show
          when={stale}
          fallback={
            <div class={s.spread}>
              <PreviewPane
                projectId={projectId}
                variant="spread"
                pages={(all) => [0, 1].filter((i) => i < all.length)}
                overlays={() => TITLE_OVERLAY}
                header={
                  <div class={s.spreadHeader}>
                    <span class={s.spreadTitle}>{t("preview.title")}</span>
                    <span class={s.liveDot} />
                    <span class={s.live}>{t("preview.liveShort")}</span>
                  </div>
                }
              />
            </div>
          }
        >
          <div class={s.windowVariant}>
            <PreviewPane projectId={projectId} variant="window" />
          </div>
        </Show>
      </div>
    </Portal>
  );
}
