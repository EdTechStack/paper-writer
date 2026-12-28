/** Small line drawings for the browser section and the setup sheet. No bitmaps. */
import type { JSX } from "solid-js";

type IconProps = { size?: number; class?: string };

const base = (size: number): JSX.SvgSVGAttributes<SVGSVGElement> => ({
  width: size,
  height: size,
  viewBox: "0 0 16 16",
  fill: "none",
  "aria-hidden": "true",
  class: undefined,
});

/** The browser window glyph of the settings rows (16 px). */
export function BrowserGlyph(props: IconProps & { muted?: boolean }) {
  return (
    <svg {...base(props.size ?? 16)} class={props.class} style={{ color: props.muted ? "var(--c-text-4)" : "var(--c-text-2)" }}>
      <rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" stroke="currentColor" stroke-width="1.2" />
      <path d="M2 6h12M4.2 4.4h.1M6 4.4h.1" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function CheckSmall(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12)} class={props.class}>
      <path d="M2.5 6.2l2.3 2.3 4.7-5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function SpinnerRing(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12)} class={props.class} role="img" aria-hidden="true">
      <circle cx="6" cy="6" r="4.5" stroke="var(--c-spinner-track)" stroke-width="1.6" />
      <path d="M6 1.5a4.5 4.5 0 0 1 4.5 4.5" stroke="var(--c-accent)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function DotsGlyph(props: IconProps) {
  return (
    <svg width={props.size ?? 14} height={props.size ?? 14} viewBox="0 0 14 14" fill="none" aria-hidden="true" class={props.class}>
      <circle cx="3" cy="7" r="1.3" fill="currentColor" />
      <circle cx="7" cy="7" r="1.3" fill="currentColor" />
      <circle cx="11" cy="7" r="1.3" fill="currentColor" />
    </svg>
  );
}

export function WarningCircle(props: IconProps) {
  return (
    <svg width={props.size ?? 15} height={props.size ?? 15} viewBox="0 0 15 15" fill="none" aria-hidden="true" class={props.class}>
      <circle cx="7.5" cy="7.5" r="7" fill="var(--c-warning)" />
      <path d="M7.5 4v4.2M7.5 10.8v.1" stroke="var(--c-bg)" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function CloseGlyph(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12)} class={props.class}>
      <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function LockGlyph(props: IconProps) {
  return (
    <svg width={props.size ?? 13} height={props.size === 15 ? 15 : 15} viewBox="0 0 13 15" fill="none" aria-hidden="true" class={props.class}>
      <rect x="1.5" y="6.5" width="10" height="7.5" rx="1.8" stroke="currentColor" stroke-width="1.3" />
      <path d="M3.8 6.5V4.6a2.7 2.7 0 0 1 5.4 0v1.9" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function CheckDisc(props: IconProps) {
  return (
    <svg width={props.size ?? 24} height={props.size ?? 24} viewBox="0 0 24 24" fill="none" aria-hidden="true" class={props.class}>
      <circle cx="12" cy="12" r="11" fill="var(--c-success)" />
      <path d="M7 12.4l3.3 3.3 6.5-7" stroke="var(--c-bg)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

export function PuzzleGlyph(props: IconProps) {
  return (
    <svg width={props.size ?? 14} height={props.size ?? 14} viewBox="0 0 14 14" fill="none" aria-hidden="true" class={props.class}>
      <path
        d="M5.5 2.8a1.5 1.5 0 0 1 3 0V4h2.7v2.8h1a1.5 1.5 0 0 1 0 3h-1v2.7H8.6v-1a1.5 1.5 0 0 0-3 0v1H2.8V9.8h1a1.5 1.5 0 0 0 0-3h-1V4h2.7z"
        stroke="currentColor"
        stroke-width="1.2"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
  );
}

export function PinGlyph(props: IconProps) {
  return (
    <svg width={props.size ?? 14} height={props.size ?? 14} viewBox="0 0 14 14" fill="none" aria-hidden="true" class={props.class}>
      <path
        d="M5 2h4l-.6 4 2.1 2.2H3.5L5.6 6zM7 8.2V12"
        stroke="var(--c-accent)"
        stroke-width="1.3"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
  );
}

export function FolderGlyph(props: IconProps & { width?: number; height?: number }) {
  return (
    <svg width={props.width ?? 42} height={props.height ?? 33.5} viewBox="0 0 42 33.5" fill="none" aria-hidden="true" class={props.class}>
      <path
        d="M1 5a2 2 0 0 1 2-2h12l4 4h21a2 2 0 0 1 2 2v22a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2z"
        fill="var(--c-accent-tint-1)"
      />
    </svg>
  );
}
