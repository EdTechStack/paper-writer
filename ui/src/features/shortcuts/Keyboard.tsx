/** The drawn keyboard (Issue 13 §3, boards 20A–20G): one group, one Tab stop, arrows move. */
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { GROUP_COLOR_VAR, keyLabels } from "./model";
import {
  layerCombo,
  layerText,
  modsKey,
  type KeyEntries,
  type KeyModel,
  type KeyboardModel,
  type Mods,
} from "./keyboardModel";
import s from "./shortcuts.module.css";

export type KeyboardProps = {
  kb: KeyboardModel;
  mods: Mods;
  entriesByKey: Map<string, KeyEntries>;
  highlightKeyIds: Set<string>;
  pressedKeyIds: Set<string>;
  changedIds: Set<string>;
  hoveredKeyId: string | null;
  activeKeyId: string | null;
  onActiveKeyId: (id: string) => void;
  onHoverKey: (id: string | null) => void;
  onActivateKey: (key: KeyModel, el: HTMLButtonElement) => void;
  filtering: boolean;
  dimmed: boolean;
  narrow: boolean;
};

function nameClass(name: string): string {
  if (name.length > 13) return s.keyNameLonger ?? "";
  if (name.length > 10) return s.keyNameLong ?? "";
  if (name.length > 8) return s.keyNameMid ?? "";
  return "";
}

function labelClass(label: string): string {
  if (!label) return "";
  if (label.length > 1) return s.keyLabelSmall ?? "";
  return "";
}

export function Keyboard(props: KeyboardProps) {
  let root!: HTMLDivElement;
  const [width, setWidth] = createSignal(props.narrow ? 932 : 976);
  const keyEls = new Map<string, HTMLButtonElement>();

  onMount(() => {
    const measure = () => {
      const w = root?.clientWidth || 0;
      if (w > 0) setWidth(w);
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => measure());
    ro.observe(root);
    onCleanup(() => ro.disconnect());
  });

  const step = () => (width() + 6) / 14.5;

  const ordered = () => [...props.kb.keys].sort((a, b) => a.row - b.row || a.s - b.s);
  const defaultTabId = () => {
    for (const key of ordered()) {
      if (props.entriesByKey.get(key.id)?.all.length) return key.id;
    }
    return ordered()[0]?.id ?? "";
  };
  const tabId = () => {
    const id = props.activeKeyId;
    if (id && props.kb.byId.has(id)) return id;
    return defaultTabId();
  };

  const entriesFor = (key: KeyModel) => props.entriesByKey.get(key.id);
  const comboFor = (key: KeyModel) => layerCombo(key, props.mods, props.kb);

  const stateOf = (ent: KeyEntries | undefined): "used" | "fixed" | "free" => {
    if (ent?.locked.length) return "fixed";
    if (ent?.changeable.length) return "used";
    return "free";
  };

  const spokenCombo = (key: KeyModel) => comboFor(key).spoken;
  const ariaName = (key: KeyModel) => {
    if (key.kind === "modifier" && key.token) {
      const on = props.mods[key.token];
      return `${key.spoken}, ${on ? "modifier on" : "modifier"}`;
    }
    const ent = entriesFor(key);
    const state = stateOf(ent);
    if (ent?.all.length) {
      const names = ent.all.map((e) => e.command.label).join(", ");
      return [key.label || key.spoken, spokenCombo(key), names, state === "fixed" ? t("shortcuts.key.fixed") : ""]
        .filter(Boolean)
        .join(", ");
    }
    if (key.system) return [key.label || key.spoken, key.name ?? "", t("shortcuts.key.fixed")].filter(Boolean).join(", ");
    return [key.label || key.spoken, spokenCombo(key), t("shortcuts.key.free")].filter(Boolean).join(", ");
  };

  const titleFor = (key: KeyModel) => {
    const ent = entriesFor(key);
    if (ent?.all.length) {
      return ent.all
        .map((e) => `${e.command.label} — ${keyLabels([e.text]).join(" / ")}`)
        .join("\n");
    }
    if (key.system) return `${key.label}${key.name ? ` · ${key.name}` : ""}`;
    if (key.kind === "modifier") return key.spoken;
    return `${comboFor(key).label} · ${t("shortcuts.key.free")}`;
  };

  const groupColor = (ent: KeyEntries | undefined): string | undefined => {
    const shown = ent?.shown;
    if (!shown) return undefined;
    return `var(${GROUP_COLOR_VAR[shown.command.group]})`;
  };

  const classFor = (key: KeyModel) => {
    const ent = entriesFor(key);
    const state = stateOf(ent);
    const activeModifier = key.kind === "modifier" && key.token && props.mods[key.token];
    const pressed = props.pressedKeyIds.has(key.id);
    const highlighted = props.highlightKeyIds.has(key.id) || props.hoveredKeyId === key.id;
    const systemFixed = !!key.system;
    const filteredOut = props.filtering && !ent?.all.length && !activeModifier && !systemFixed;
    return cx(
      s.key,
      key.row === 0 && s.keyFunction,
      key.half === "top" && s.keyHalfTop,
      key.half === "bottom" && s.keyHalfBottom,
      key.tall && s.keyTall,
      key.kind === "modifier" && s.keyModifier,
      pressed && s.keyPressed,
      !pressed && activeModifier && s.keyModifierActive,
      !pressed && !activeModifier && (state === "fixed" || systemFixed) && s.keyFixed,
      !pressed && !activeModifier && state === "used" && s.keyUsed,
      !pressed && !activeModifier && state === "free" && !systemFixed && s.keyFree,
      state === "fixed" && !systemFixed && s.keyFixedCommand,
      highlighted && s.keyHighlight,
      filteredOut && s.keyFilteredOut,
      props.dimmed && s.keyDimmed,
    );
  };

  const labelFor = (key: KeyModel) => key.label || key.glyph || "";

  const nameFor = (key: KeyModel): string => {
    const ent = entriesFor(key);
    const pressed = props.pressedKeyIds.has(key.id);
    if (pressed) {
      const shown = ent?.shown;
      if (shown) return shown.command.short;
      return "";
    }
    if (key.system) return key.name ?? "";
    if (key.kind === "modifier") return "";
    if (ent?.shown) return ent.shown.command.short;
    return "";
  };

  const focusKey = (id: string | null) => {
    if (!id) return;
    const el = keyEls.get(id);
    if (!el) return;
    props.onActiveKeyId(id);
    el.focus({ preventScroll: true });
  };

  const onKeyDown = (e: KeyboardEvent, key: KeyModel) => {
    if (e.key === "Enter" || e.code === "Space") {
      e.preventDefault();
      props.onActivateKey(key, e.currentTarget as HTMLButtonElement);
      return;
    }
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) return;
    e.preventDefault();
    const keys = ordered();
    const rows = [...new Set(keys.map((k) => k.row))].sort((a, b) => a - b);
    const center = (k: KeyModel) => k.s + k.units / 2;
    let target: KeyModel | undefined;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      const row = keys.filter((k) => k.row === key.row).sort((a, b) => a.s - b.s);
      const i = row.findIndex((k) => k.id === key.id);
      target = row[Math.max(0, Math.min(row.length - 1, i + (e.key === "ArrowLeft" ? -1 : 1)))];
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      if (key.id === "fixed:down" && e.key === "ArrowUp") target = props.kb.byId.get("fixed:up");
      else if (key.id === "fixed:up" && e.key === "ArrowDown") target = props.kb.byId.get("fixed:down");
      else {
        const ri = rows.indexOf(key.row);
        const nextRow = rows[Math.max(0, Math.min(rows.length - 1, ri + (e.key === "ArrowUp" ? -1 : 1)))];
        if (nextRow !== key.row) {
          const row = keys.filter((k) => k.row === nextRow);
          target = row.reduce((best, k) =>
            Math.abs(center(k) - center(key)) < Math.abs(center(best) - center(key)) ? k : best,
          );
        }
      }
    } else if (e.key === "Home" || e.key === "End") {
      const row = keys.filter((k) => k.row === key.row).sort((a, b) => a.s - b.s);
      target = e.key === "Home" ? row[0] : row[row.length - 1];
    }
    if (target) focusKey(target.id);
  };


  return (
    <div
      ref={root}
      class={cx(s.keyboard, props.narrow && s.keyboardNarrow, props.dimmed && s.keyboardDimmed)}
      role="group"
      aria-label={t("shortcuts.keyboard.label", { layer: layerText(props.mods) })}
      data-layer={modsKey(props.mods)}
    >
      <For each={ordered()}>
        {(key) => {
          const ent = () => entriesFor(key);
          const activeModifier = () => key.kind === "modifier" && key.token && props.mods[key.token];
          const pressed = () => props.pressedKeyIds.has(key.id);
          const label = () => labelFor(key);
          const name = () => nameFor(key);
          const color = () => groupColor(ent());
          const showLabel = () => {
            if (key.half && key.id === "fixed:up") return true;
            return !!label();
          };
          return (
            <button
              ref={(el) => {
                keyEls.set(key.id, el);
              }}
              type="button"
              class={classFor(key)}
              style={{
                left: `${step() * key.s}px`,
                width: `${step() * key.units - 6}px`,
                ...(color() ? { "--group-color": color() } : {}),
              }}
              data-key={key.id}
              data-row={key.row}
              tabIndex={tabId() === key.id ? 0 : -1}
              aria-label={ariaName(key)}
              title={titleFor(key)}
              aria-pressed={key.kind === "modifier" ? !!activeModifier() : undefined}
              onFocus={() => props.onActiveKeyId(key.id)}
              onPointerEnter={() => props.onHoverKey(key.id)}
              onPointerLeave={() => props.onHoverKey(null)}
              onClick={(e) => props.onActivateKey(key, e.currentTarget)}
              onKeyDown={(e) => onKeyDown(e, key)}
              data-pressed={pressed() ? "true" : undefined}
              data-active-modifier={activeModifier() ? "true" : undefined}
              data-highlight={
                props.highlightKeyIds.has(key.id) || props.hoveredKeyId === key.id ? "true" : undefined
              }
            >
              <Show when={showLabel()}>
                <span class={cx(s.keyLabel, stateOf(ent()) === "fixed" || key.system ? s.keyLabelFixed : "", pressed() || activeModifier() ? s.keyLabelOn : "", labelClass(label()))}>
                  {label()}
                </span>
              </Show>
              <Show when={name()}>
                <span
                  class={cx(
                    s.keyName,
                    stateOf(ent()) === "fixed" || key.system ? s.keyNameFixed : "",
                    pressed() || activeModifier() ? s.keyNameOn : "",
                    nameClass(name()),
                  )}
                >
                  {name()}
                </span>
              </Show>
              <Show when={ent()?.shown && props.changedIds.has(ent()!.shown!.command.id)}>
                <span class={s.keyChangedDot} aria-hidden="true" />
              </Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}
