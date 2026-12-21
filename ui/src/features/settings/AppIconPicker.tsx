/**
 * Settings › General › App icon (Issue 6c; Paper "10A Settings — General · App icon (6c)"):
 * a radio group of 7 tiles. Automatic is the White and Dark artworks split down the middle.
 * Arrow keys move the selection (roving focus), like `RadioGroup`.
 */
import { For, Show } from "solid-js";
import { cx } from "~/components";
import type { AppIcon } from "~/ipc/bindings";
import { t } from "~/i18n";
import { APP_ICONS, appIconArtwork } from "./appIcon";
import s from "./AppIconPicker.module.css";

export function AppIconPicker(props: { value: AppIcon; onChange: (icon: AppIcon) => void; label: string }) {
  const items = new Map<AppIcon, HTMLButtonElement>();

  const onKeyDown = (e: KeyboardEvent) => {
    const i = APP_ICONS.indexOf(props.value);
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = APP_ICONS[(i + step + APP_ICONS.length) % APP_ICONS.length] ?? "automatic";
    props.onChange(next);
    items.get(next)?.focus();
  };

  return (
    <div role="radiogroup" aria-label={props.label} class={s.tiles} onKeyDown={onKeyDown}>
      <For each={APP_ICONS}>
        {(icon) => {
          const on = () => props.value === icon;
          return (
            <button
              ref={(el) => items.set(icon, el)}
              type="button"
              role="radio"
              aria-checked={on()}
              tabIndex={on() ? 0 : -1}
              class={s.tile}
              data-icon={icon}
              onClick={() => props.onChange(icon)}
            >
              <span class={cx(s.icon, on() && s.on)}>
                <img class={s.art} src={appIconArtwork(icon === "automatic" ? "white" : icon)} alt="" draggable={false} />
                <Show when={icon === "automatic"}>
                  <img class={`${s.art} ${s.darkHalf}`} src={appIconArtwork("dark")} alt="" draggable={false} />
                </Show>
              </span>
              <span class={cx(s.caption, on() && s.captionOn)}>
                {t(`shell.settings.general.appIcon.${icon}`)}
              </span>
            </button>
          );
        }}
      </For>
    </div>
  );
}
