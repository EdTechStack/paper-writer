import { t } from "~/i18n";
/** Table/grid cells shared by 01A, 01E, 01G and 00G (Paper values in the CSS). */
import { For, Show } from "solid-js";
import type { CitedChip, HighlightColor, ReadingState } from "~/ipc/client";
import { cx } from "~/components";
import { KIND_LABEL } from "~/lib/format";
import { projectById } from "~/shell/stores";
import { readFill, readLabel, segments, type Segment } from "./model";
import s from "./Cells.module.css";

export function Marked(props: { text: string; ranges?: readonly (readonly [number, number])[] | null; class?: string }) {
  return (
    <For each={segments(props.text, props.ranges)}>
      {(seg: Segment) => (seg.hit ? <mark class={cx(s.hit, props.class)}>{seg.text}</mark> : <>{seg.text}</>)}
    </For>
  );
}

/** READ column: 48×4 bar + "Done" / "72%" / "Unread". `variant="card"` = grid card (flex bar, 3 high). */
export function ReadCell(props: { reading: ReadingState; percent: number; onAccent?: boolean; variant?: "row" | "card" }) {
  const fill = () => readFill(props.reading, props.percent);
  return (
    <span class={cx(s.read, props.variant === "card" && s.readCard)}>
      <span class={cx(s.bar, props.onAccent && s.barOnAccent)}>
        <span class={s.fill} style={{ width: `${fill()}%` }} />
      </span>
      <span class={s.readLabel}>{readLabel(props.reading, props.percent)}</span>
    </span>
  );
}

/** 01J READ cell: dashed file + "PDF not on this Mac", or "Downloading…". */
export function MissingPdfCell(props: { downloading?: boolean; onAccent?: boolean }) {
  return (
    <span class={cx(s.missing, props.onAccent && s.missingOnAccent)}>
      <Show
        when={props.downloading}
        fallback={<span>{t("research.pDFNotOnThisMac")}</span>}
      >
        <span class={s.missingSpin} aria-hidden="true" />
        <span>{t("research.downloading")}</span>
      </Show>
    </span>
  );
}

/** CITED IN chips ("Ch 2", "Ch 3"), or a muted "—". */
export function CitedCell(props: { chips: readonly CitedChip[]; onAccent?: boolean }) {
  return (
    <span class={s.cited}>
      <Show when={props.chips.length} fallback={<span class={cx(s.dash, props.onAccent && s.dashOnAccent)}>—</span>}>
        <For each={props.chips.slice(0, 2)}>
          {(c) => (
            <span class={cx(s.chip, props.onAccent && s.chipOnAccent)} title={c.lines.length ? `${c.file}: line ${c.lines.join(", ")}` : c.file}>
              {c.label}
            </span>
          )}
        </For>
      </Show>
    </span>
  );
}

/** A project as the 00G PROJECT column names it: its kind ("Master’s Thesis", "Seminar Paper"). */
export function projectLabel(projectId: string, fallback?: string | null): string {
  const p = projectById(projectId);
  return p ? KIND_LABEL[p.kind] : (fallback ?? "—");
}

/** 00G PROJECT column: "Master’s Thesis" chip + "+1" (titles in the tooltip). */
export function ProjectCell(props: { projectId: string; fallback: string | null; others: readonly string[]; onAccent?: boolean }) {
  const title = (id: string) => projectById(id)?.title ?? "";
  return (
    <span class={s.project}>
      <span class={cx(s.projectChip, props.onAccent && s.projectChipOnAccent)} title={title(props.projectId)}>
        {projectLabel(props.projectId, props.fallback)}
      </span>
      <Show when={props.others.length}>
        <span class={s.more} title={props.others.map(title).join(", ")}>
          +{props.others.length}
        </span>
      </Show>
    </span>
  );
}

const BAR: Record<HighlightColor, string> = {
  yellow: "var(--c-hl-yellow)",
  green: "var(--c-hl-green)",
  blue: "var(--c-hl-blue)",
  pink: "var(--c-hl-pink)",
};
export const highlightColor = (c: HighlightColor) => BAR[c];
