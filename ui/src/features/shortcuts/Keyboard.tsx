/** The drawn keyboard (Issue 13 §3, boards 20A–20G): one group, one Tab stop, arrows move. */
import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { GROUP_COLOR_VAR, keyLabels } from "./model";
import {
  isoEnterPath,
  keyGeometry,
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
  /** Keys of the commands matching the filter and place; null = nothing is filtered. */
  matchKeyIds: Set<string> | null;
  /** Keys of the list row under the pointer (empty = none), and its command's short name. */
  highlightKeyIds: Set<string>;
  highlightName: string | null;
  pressedKeyIds: Set<string>;
  changedIds: Set<string>;
  hoveredKeyId: string | null;
  activeKeyId: string | null;
  /** While recording only the physically held modifier codes light up; null = layer shows both sides. */
  heldCodes: string[] | null;
  onActiveKeyId: (id: string) => void;
  onHoverKey: (id: string | null) => void;
  onActivateKey: (key: KeyModel, el: HTMLButtonElement) => void;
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

  const keyHeight = () => (props.narrow ? 40 : 48);
  const geometry = createMemo(() =>
    keyGeometry(props.kb, {
      width: width(),
      keyHeight: keyHeight(),
      fHeight: props.narrow ? 24 : 28,
      gap: 6,
      halfGap: 3,
    }),
  );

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

  const modifierOn = (key: KeyModel): boolean => {
    if (key.kind !== "modifier" || !key.token) return false;
    if (props.heldCodes !== null) return !!key.modifierCode && props.heldCodes.includes(key.modifierCode);
    return !!props.mods[key.token];
  };

  /**
   * Blue: a key pressed while recording, a modifier of the shown layer, or a key under the pointer.
   * Pointing at a row shows exactly its keys, so a layer modifier it doesn't use goes out.
   */
  const lit = (key: KeyModel): boolean =>
    props.pressedKeyIds.has(key.id) || props.hoveredKeyId === key.id || (asked(key) && !isTwin(key));
  const asked = (key: KeyModel): boolean =>
    props.highlightKeyIds.size > 0 ? props.highlightKeyIds.has(key.id) : modifierOn(key);
  /**
   * The right ⌘, ⌥, ⇧ or Ctrl does the same as the left one, so it only gets a blue outline.
   * While recording, the key really held is filled, on either side.
   */
  const isTwin = (key: KeyModel): boolean => props.heldCodes === null && !!key.modifierCode?.endsWith("Right");
  const outlined = (key: KeyModel): boolean => !lit(key) && asked(key);

  const spokenCombo = (key: KeyModel) => comboFor(key).spoken;
  const ariaName = (key: KeyModel) => {
    if (key.kind === "modifier" && key.token) {
      return `${key.spoken}, ${modifierOn(key) ? "modifier on" : "modifier"}`;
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
    const on = lit(key);
    const twin = outlined(key);
    const systemFixed = !!key.system;
    const filteredOut =
      props.matchKeyIds !== null && !props.matchKeyIds.has(key.id) && !on && !twin && !systemFixed;
    return cx(
      s.key,
      key.row === 0 && s.keyFunction,
      key.half === "top" && s.keyHalfTop,
      key.half === "bottom" && s.keyHalfBottom,
      key.tall && s.keyIsoEnter,
      key.kind === "modifier" && s.keyModifier,
      on && s.keyOn,
      twin && s.keyTwin,
      !on && (state === "fixed" || systemFixed) && s.keyFixed,
      !on && state === "used" && s.keyUsed,
      !on && !twin && state === "free" && !systemFixed && s.keyFree,
      state === "fixed" && !systemFixed && s.keyFixedCommand,
      filteredOut && s.keyFilteredOut,
      props.dimmed && s.keyDimmed,
    );
  };

  const labelFor = (key: KeyModel) => key.label || key.glyph || "";

  const nameFor = (key: KeyModel): string => {
    const ent = entriesFor(key);
    const pressed = props.pressedKeyIds.has(key.id);
    let name = "";
    if (props.highlightKeyIds.has(key.id) && key.kind !== "modifier") {
      name = props.highlightName ?? "";
    } else if (pressed) {
      const shown = ent?.shown;
      name = shown ? shown.command.short : "";
    } else if (key.system) {
      name = key.name ?? "";
    } else if (key.kind === "modifier") {
      name = "";
    } else if (ent?.shown) {
      name = ent.shown.command.short;
    }
    if (!name) return "";
    // The F row has no room for a name; half-height keys only when it fits (↑ Start).
    if (key.row === 0) return "";
    if (key.half) {
      // The key shows its own arrow already: "← File", not "← File ←".
      const bare = name.replace(/\s*[←→↑↓]$/, "");
      return Array.from(bare).length > 9 ? "" : bare;
    }
    return name;
  };

  const isoFill = (key: KeyModel): string => {
    const ent = entriesFor(key);
    const state = stateOf(ent);
    if (lit(key)) return "var(--c-accent)";
    if (key.system || state === "fixed") return "var(--c-key-fixed-fill)";
    return "var(--c-bg)";
  };
  const isoStroke = (key: KeyModel): string => {
    const ent = entriesFor(key);
    const state = stateOf(ent);
    if (lit(key)) return "var(--c-accent)";
    if (key.system || state === "fixed") return "none";
    if (state === "used") return "var(--key-ring)";
    return "var(--c-key-field-ring)";
  };
  const isoStrokeWidth = (key: KeyModel): number => {
    const ent = entriesFor(key);
    const state = stateOf(ent);
    if (isoStroke(key) === "none") return 0;
    if (lit(key)) return 0.5;
    return state === "used" ? 1 : 0.5;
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
          const activeModifier = () => modifierOn(key);
          const pressed = () => props.pressedKeyIds.has(key.id);
          const label = () => labelFor(key);
          const name = () => nameFor(key);
          const color = () => groupColor(ent());
          const box = () => geometry().get(key.id);
          const specialFree = () => {
            if (lit(key) || outlined(key)) return false;
            if (key.kind !== "special" && key.kind !== "modifier") return false;
            if (/^fixed:F/.test(key.id)) return false;
            return !key.system && stateOf(ent()) === "free";
          };
          return (
            <button
              ref={(el) => {
                keyEls.set(key.id, el);
              }}
              type="button"
              class={classFor(key)}
              style={{
                left: `${box()?.left ?? 0}px`,
                top: `${box()?.top ?? 0}px`,
                width: `${box()?.width ?? 0}px`,
                height: `${box()?.height ?? 0}px`,
                ...(color() ? { "--group-color": color() } : {}),
              }}
              data-key={key.id}
              data-row={key.row}
              data-shape={box()?.shape}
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
              data-lit={lit(key) ? "full" : outlined(key) ? "outline" : undefined}
              data-highlight={
                props.highlightKeyIds.has(key.id) || props.hoveredKeyId === key.id ? "true" : undefined
              }
            >
              <Show when={box()?.shape === "isoEnter" && box()}>
                {(b) => (
                  <svg
                    class={s.keyShape}
                    viewBox={`0 0 ${b().width} ${b().height}`}
                    preserveAspectRatio="none"
                    aria-hidden="true"
                  >
                    <path
                      d={isoEnterPath(b().width, b().height, keyHeight(), b().bottomOffset)}
                      fill={isoFill(key)}
                      stroke={isoStroke(key)}
                      stroke-width={isoStrokeWidth(key)}
                      stroke-linejoin="round"
                    />
                  </svg>
                )}
              </Show>
              <Show when={label()}>
                <span
                  class={cx(
                    s.keyLabel,
                    stateOf(ent()) === "fixed" || key.system ? s.keyLabelFixed : "",
                    specialFree() ? s.keyLabelSpecial : "",
                    lit(key) ? s.keyLabelOn : "",
                    labelClass(label()),
                  )}
                >
                  {label()}
                </span>
              </Show>
              <Show when={name()}>
                <span
                  class={cx(
                    s.keyName,
                    stateOf(ent()) === "fixed" || key.system ? s.keyNameFixed : "",
                    lit(key) ? s.keyNameOn : "",
                    nameClass(name()),
                  )}
                >
                  {name()}
                </span>
              </Show>
              <Show when={!lit(key) && ent()?.shown && props.changedIds.has(ent()!.shown!.command.id)}>
                <span class={s.keyChangedDot} aria-hidden="true" />
              </Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}
