import { Show } from "solid-js";
import { IconButton, ProgressDots, ZoomValue } from "~/components";
import bottom from "~/components/BottomBar.module.css";
import { cx } from "~/components/lib/overlay";
import { ChevronLeftSmall, ChevronRightSmall } from "~/design/icons";
import { t } from "~/i18n";
import { ZoomIn, ZoomOut } from "./icons";
import { pageDots } from "./layout";
import s from "./PreviewPane.module.css";

export type PagePillProps = {
  /** 0-based position among the shown pages. */
  index: number;
  count: number;
  /** Displayed page number (1-based) and document total ("23 / 42"). */
  page: number;
  total: number;
  onPrev: () => void;
  onNext: () => void;
  /** Tab variant (03C): divider + "− 100% +". */
  /** `onSet`: a typed percentage (the pane clamps it). */
  zoom?: { percent: number; canIn: boolean; canOut: boolean; onIn: () => void; onOut: () => void; onSet: (percent: number) => void };
};

/** Glass floating page pill on the shared bottom line (03A / 03C, 05a rule 7). */
export function PagePill(props: PagePillProps) {
  const dots = () => pageDots(props.index, props.count);
  return (
    <div class={cx(s.pill, bottom.bar, bottom.line, bottom.center)} role="toolbar" aria-label={t("preview.pages")}>
      <IconButton
        variant="nav"
        label={t("preview.previousPage")}
        icon={<ChevronLeftSmall />}
        disabled={props.index <= 0}
        onClick={() => props.onPrev()}
      />
      <Show when={dots().count > 1}>
        <ProgressDots variant="pager" count={dots().count} index={dots().active} label={t("preview.position")} />
      </Show>
      <span class={s.pillLabel} aria-live="polite">
        {props.page} / {props.total}
      </span>
      <IconButton
        variant="nav"
        label={t("preview.nextPage")}
        icon={<ChevronRightSmall />}
        disabled={props.index >= props.count - 1}
        onClick={() => props.onNext()}
      />
      <Show when={props.zoom}>
        {(z) => (
          <>
            <div class={s.pillDivider} />
            <div class={s.zoom}>
              <IconButton variant="nav" label={t("preview.zoomOut")} icon={<ZoomOut />} disabled={!z().canOut} onClick={() => z().onOut()} />
              <ZoomValue class={s.zoomValue} percent={z().percent} label={t("preview.zoomLevel")} onSet={(p) => z().onSet(p)} />
              <IconButton variant="nav" label={t("preview.zoomIn")} icon={<ZoomIn />} disabled={!z().canIn} onClick={() => z().onIn()} />
            </div>
          </>
        )}
      </Show>
    </div>
  );
}
