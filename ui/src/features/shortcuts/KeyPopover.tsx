/**
 * Small popover for one key on the picture (20A notes, "Click a key"):
 * used keys list their commands with Change keys… / Remove, free keys offer a
 * searchable command picker, fixed keys say why they can't be changed.
 */
import { createSignal, For, Show } from "solid-js";
import { Button } from "~/components/Button";
import { Popover } from "~/components/Popover";
import { Search } from "~/design/icons";
import { t } from "~/i18n";
import type { Command } from "~/shell/keyboardMap";
import type { KeyEntries, KeyModel, LayerCombo, Mods, KeyboardModel } from "./keyboardModel";
import {
  GROUP_COLOR_VAR,
  commandMatchesQuery,
  currentKeyTexts,
  keyLabels,
  placeLabel,
} from "./model";
import s from "./shortcuts.module.css";

export type KeyPopoverProps = {
  anchor: HTMLElement;
  keyModel: KeyModel;
  kb: KeyboardModel;
  mods: Mods;
  combo: LayerCombo;
  state: "used" | "free" | "fixed";
  entries?: KeyEntries;
  fixedName?: string;
  candidates: Command[];
  freeReason: string | null;
  onClose: () => void;
  onStartRecord: (cmd: Command) => void;
  onRemove: (cmd: Command) => void;
  onChooseCommand: (cmd: Command, keys: string[]) => void;
};

export function KeyPopover(props: KeyPopoverProps) {
  // Keep the anchor element itself: after onClose the component may unmount
  // before Popover returns focus to it.
  const anchor = props.anchor;
  const [picking, setPicking] = createSignal(false);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  let input: HTMLInputElement | undefined;

  const where = () => {
    if (props.state === "free") return t("shortcuts.popover.free");
    if (props.state === "fixed") return t("shortcuts.popover.fixed");
    const place = props.entries?.shown?.command.place;
    return place ? placeLabel(place) : t("shortcuts.place.everywhere");
  };

  const pickerList = () => {
    const q = query().trim();
    if (!q) return props.candidates;
    return props.candidates.filter((cmd) => commandMatchesQuery(cmd, q));
  };

  const choose = (cmd: Command) => {
    const text = props.combo.text;
    if (!text) return;
    props.onChooseCommand(cmd, [text]);
  };

  const onSearchKey = (e: KeyboardEvent) => {
    const list = pickerList();
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelected((i) => Math.min(list.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelected((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const cmd = list[selected()] ?? list[0];
      if (cmd) choose(cmd);
    }
  };

  const popoverLabel = () => t("shortcuts.popover.label", { keys: props.combo.label });

  return (
    <Popover
      open
      onClose={props.onClose}
      anchor={anchor}
      placement="bottom-start"
      offset={8}
      material="plain"
      width={310}
      class={s.keyPopover}
      label={popoverLabel()}
    >
      <div class={s.popBody}>
        <div class={s.popHeader}>
          <kbd class={s.popCombo}>{props.combo.label}</kbd>
          <span class={s.popWhere}>{where()}</span>
        </div>

        <Show when={props.state === "used"}>
          <div class={s.popCommands}>
            <For each={props.entries?.all ?? []}>
              {(entry) => (
                <div class={s.popCommandBlock}>
                  <div class={s.popCommand}>
                    <span
                      class={s.groupDot}
                      style={{ "--dot": `var(${GROUP_COLOR_VAR[entry.command.group]})` }}
                      aria-hidden="true"
                    />
                    <span class={s.popCommandLabel}>{entry.command.label}</span>
                  </div>
                  <div class={s.popActions}>
                    <Button variant="secondary" size={30} onClick={() => props.onStartRecord(entry.command)}>
                      {t("shortcuts.popover.change")}
                    </Button>
                    <Button variant="secondary" size={30} onClick={() => props.onRemove(entry.command)}>
                      {t("shortcuts.popover.remove")}
                    </Button>
                  </div>
                </div>
              )}
            </For>
          </div>
        </Show>

        <Show when={props.state === "fixed"}>
          <Show
            when={props.entries?.locked.length}
            fallback={
              <p class={s.popText}>
                {props.fixedName
                  ? t("shortcuts.popover.cannotChangeNamed", { name: props.fixedName })
                  : t("shortcuts.popover.cannotChange")}
              </p>
            }
          >
            <Show
              when={(props.entries?.locked.length ?? 0) === 1}
              fallback={
                <>
                  <div class={s.popCommands}>
                    <For each={props.entries?.locked ?? []}>
                      {(entry) => (
                        <div class={s.popCommand}>
                          <span
                            class={s.groupDot}
                            style={{ "--dot": `var(${GROUP_COLOR_VAR[entry.command.group]})` }}
                            aria-hidden="true"
                          />
                          <span class={s.popCommandLabel}>{entry.command.label}</span>
                        </div>
                      )}
                    </For>
                  </div>
                  <p class={s.popText}>{t("shortcuts.popover.cannotChange")}</p>
                </>
              }
            >
              <p class={s.popText}>
                {t("shortcuts.popover.cannotChangeNamed", {
                  name: props.entries?.locked[0]?.command.label ?? props.fixedName ?? "",
                })}
              </p>
            </Show>
          </Show>
        </Show>

        <Show when={props.state === "free"}>
          <p class={s.popText}>{t("shortcuts.popover.empty")}</p>
          <Show
            when={props.candidates.length > 0}
            fallback={
              <Show when={props.freeReason}>
                <p class={s.popReason} role="status">
                  {props.freeReason}
                </p>
              </Show>
            }
          >
            <Show
              when={picking()}
              fallback={
                <div>
                  <Button
                    variant="primary"
                    size={30}
                    onClick={() => {
                      setPicking(true);
                      queueMicrotask(() => input?.focus());
                    }}
                  >
                    {t("shortcuts.popover.choose")}
                  </Button>
                </div>
              }
            >
              <div class={s.picker}>
                <label class={s.pickerSearch}>
                  <Search size={14} class={s.pickerIcon} />
                  <input
                    ref={input}
                    type="search"
                    value={query()}
                    placeholder={t("shortcuts.popover.find")}
                    spellcheck={false}
                    autocomplete="off"
                    onInput={(e) => {
                      setQuery(e.currentTarget.value);
                      setSelected(0);
                    }}
                    onKeyDown={onSearchKey}
                    aria-label={t("shortcuts.popover.find")}
                  />
                </label>
                <div class={s.pickerList}>
                  <For each={pickerList()}>
                    {(cmd, i) => (
                      <button
                        type="button"
                        class={`${s.pickerRow}${i() === selected() ? ` ${s.pickerRowSelected}` : ""}`}
                        onPointerEnter={() => setSelected(i())}
                        onClick={() => choose(cmd)}
                      >
                        <span class={s.pickerLabel}>{cmd.label}</span>
                        <span class={s.pickerKeys}>
                          {keyLabels(currentKeyTexts(cmd)).join(" / ") || t("shortcuts.popover.noShortcut")}
                        </span>
                      </button>
                    )}
                  </For>
                </div>
              </div>
            </Show>
          </Show>
        </Show>
      </div>
    </Popover>
  );
}
