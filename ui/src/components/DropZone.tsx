import { createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { bindPress } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./DropZone.module.css";

export type DropZoneProps = {
  /** Called with dropped files (DOM drops; Tauri OS drops are wired by features). */
  onFiles?: (files: File[]) => void;
  /** Click / Enter / Space (e.g. open a file picker). */
  onActivate?: () => void;
  /** Force the "dragging over" look (gallery, deep links, Tauri drag events). */
  active?: boolean;
  /** Accessible name. */
  label: string;
  class?: string;
  style?: JSX.CSSProperties;
  children: JSX.Element;
};

/**
 * Dashed drop target. Idle (00D "Import template…"): `--c-dropzone-bg`, 1 px
 * dashed `--c-dropzone-border`, radius 14. Active (01B): 1.5 px dashed accent,
 * radius 12, tinted `#2F6BEB0A` (overview §7.5).
 */
export function DropZone(props: DropZoneProps) {
  const [over, setOver] = createSignal(false);
  let zone!: HTMLDivElement;
  let depth = 0;
  onMount(() => onCleanup(bindPress(zone)));
  return (
    <div
      ref={zone}
      role="button"
      tabIndex={0}
      aria-label={props.label}
      class={cx(s.zone, (props.active || over()) && s.active, props.class)}
      style={props.style}
      onClick={() => props.onActivate?.()}
      onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), props.onActivate?.())}
      onDragEnter={(e) => {
        e.preventDefault();
        depth += 1;
        setOver(true);
      }}
      onDragOver={(e) => e.preventDefault()}
      onDragLeave={() => {
        depth = Math.max(0, depth - 1);
        if (depth === 0) setOver(false);
      }}
      onDrop={(e) => {
        e.preventDefault();
        depth = 0;
        setOver(false);
        const files = Array.from(e.dataTransfer?.files ?? []);
        if (files.length) props.onFiles?.(files);
      }}
    >
      {props.children}
    </div>
  );
}
