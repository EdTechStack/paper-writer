import { createSignal, Show } from "solid-js";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { CheckBold } from "~/design/icons";
import { cx } from "./lib/overlay";
import s from "./Avatar.module.css";

export type AvatarProps = {
  /** Full name; initials are derived ("Lena Hoffmann" → "LH"). */
  name: string;
  /** Image URL (e.g. cached GitHub avatar); falls back to initials on error. */
  src?: string | null;
  /** 24 (sidebar footer) or 36 (11F account card). */
  size?: 24 | 36;
  /** `default` sidebar gradient, `github` 11F gradient. */
  gradient?: "default" | "github";
  /** Green check badge (11F "signed in"). */
  badge?: boolean;
  class?: string;
};

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  const first = parts[0]![0] ?? "";
  const last = parts.length > 1 ? (parts[parts.length - 1]![0] ?? "") : "";
  return (first + last).toUpperCase();
}

/** User avatar circle (overview §7.1 "Avatar"). */
export function Avatar(props: AvatarProps) {
  const [failed, setFailed] = createSignal(false);
  const size = () => props.size ?? 24;
  return (
    <span
      class={cx(s.avatar, size() === 36 && s.lg, props.gradient === "github" && s.github, props.class)}
      role="img"
      aria-label={props.name}
    >
      <Show when={props.src && !failed()} fallback={<span class={s.initials}>{initials(props.name)}</span>}>
        <img class={s.img} src={rewriteSchemeUrl(props.src!)} alt="" onError={() => setFailed(true)} />
      </Show>
      <Show when={props.badge}>
        <span class={s.badge}>
          <CheckBold size={9} strokeWidth={2.2} color="var(--c-bg)" />
        </span>
      </Show>
    </span>
  );
}
