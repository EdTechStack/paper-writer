import { createMemo, createSignal, For, Match, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";
import { CheckMenu } from "~/design/icons";
import { Swap } from "~/design/motion";
import { t } from "~/i18n";
import { Kbd } from "./Kbd";
import { ComingSoonPill } from "./Pill";
import { Popover, type PopoverAnchor } from "./Popover";
import type { Placement } from "./lib/position";
import { createId, cx } from "./lib/overlay";
import s from "./Menu.module.css";

export type MenuItem = {
  kind?: "item";
  id: string;
  label: string;
  /** Second line (00E "Retrieval-Augmented LMs · Typst"). */
  subtitle?: string;
  icon?: JSX.Element;
  /** Shortcut hint, e.g. "⌘⇧P". */
  shortcut?: string;
  /** Trailing accent check (current project / selected option). */
  checked?: boolean;
  /** `accent` (00E "+ New Project…"), `danger`. */
  tone?: "default" | "accent" | "danger";
  disabled?: boolean;
  comingSoon?: boolean;
  /** Trailing JSX (pills like "Unofficial"). */
  trailing?: JSX.Element;
  /** Opens to the right on hover, → or ↩ (app menu, 16C). */
  submenu?: readonly MenuEntry[];
};
export type MenuEntry = MenuItem | { kind: "separator" } | { kind: "header"; label: string };

export type MenuProps = {
  items: readonly MenuEntry[];
  onSelect: (id: string) => void;
  /** Accessible name. */
  label?: string;
  /** Type-to-filter: typing narrows items by label/subtitle (00E). */
  filterable?: boolean;
  /** Called on Escape (Popover also handles it). */
  onClose?: () => void;
  class?: string;
  /** Submenu that is open from the start (deep link). */
  openSubmenu?: string;
};

/** Hover time before a submenu opens or changes; short diagonal moves cross other rows. */
const SUBMENU_DELAY = 120;

const isItem = (e: MenuEntry): e is MenuItem => !e.kind || e.kind === "item";

/**
 * Menu list (00E rows, glass menus). Keyboard: ↑/↓/Home/End move, ↩/Space
 * select, typing filters (when `filterable`). Uses `aria-activedescendant`, so
 * focus stays on the list.
 */
export function Menu(props: MenuProps) {
  return <MenuLevel {...props} />;
}

function MenuLevel(props: MenuProps & { /** Set in a submenu: ← returns to the menu it belongs to. */ onBack?: () => void }) {
  const base = createId("menu");
  let root!: HTMLDivElement;
  const [query, setQuery] = createSignal("");
  const visible = createMemo(() => {
    const q = query().trim().toLowerCase();
    if (!q) return props.items;
    return props.items.filter(
      (e) => isItem(e) && (e.label.toLowerCase().includes(q) || e.subtitle?.toLowerCase().includes(q)),
    );
  });
  const selectable = createMemo(() => visible().filter(isItem).filter((i) => !i.disabled && !i.comingSoon));
  const [active, setActive] = createSignal<string | null>(null);
  /** A submenu opened by hover shows no active row until the pointer or the focus enters it. */
  const [entered, setEntered] = createSignal(!props.onBack);
  const [openSub, setOpenSub] = createSignal<string | null>(props.openSubmenu ?? null);
  let hover: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(hover));
  const activeId = () => (entered() ? firstActive() : null);
  const firstActive = () => openSub() ?? active() ?? selectable().find((i) => i.checked)?.id ?? selectable()[0]?.id ?? null;

  const enterSub = (id: string) => {
    setOpenSub(id);
    setActive(id);
    root.querySelector<HTMLElement>("[data-submenu]")?.focus({ preventScroll: true });
  };
  const leaveSub = () => {
    setActive(openSub());
    setOpenSub(null);
    root.focus({ preventScroll: true });
  };
  const choose = (item: MenuItem) => (item.submenu ? enterSub(item.id) : props.onSelect(item.id));

  const onRowMove = (item: MenuItem) => {
    setEntered(true);
    if (openSub() === item.id) {
      clearTimeout(hover);
      hover = undefined;
      return void setActive(item.id);
    }
    if (!openSub() && !item.submenu) return void setActive(item.id);
    if (active() === item.id && hover) return;
    setActive(item.id);
    clearTimeout(hover);
    hover = setTimeout(() => {
      hover = undefined;
      setOpenSub(item.submenu ? item.id : null);
      root.focus({ preventScroll: true });
    }, SUBMENU_DELAY);
  };

  const activate = (id: string | undefined) => {
    setOpenSub(null);
    setActive(id ?? null);
  };
  const step = (d: number) => {
    const list = selectable();
    if (!list.length) return;
    const i = list.findIndex((x) => x.id === activeId());
    activate(list[(i + d + list.length) % list.length]!.id);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (props.onBack) e.stopPropagation();
    if (e.key === "ArrowLeft" && props.onBack) props.onBack();
    else if (e.key === "ArrowRight" && !props.filterable) {
      const item = selectable().find((i) => i.id === activeId());
      if (item?.submenu) enterSub(item.id);
    } else if (e.key === "ArrowDown") step(1);
    else if (e.key === "ArrowUp") step(-1);
    else if (e.key === "Home") activate(selectable()[0]?.id);
    else if (e.key === "End") activate(selectable().at(-1)?.id);
    else if (e.key === "Enter" || e.key === " ") {
      const item = selectable().find((i) => i.id === activeId());
      if (item) choose(item);
    } else if (e.key === "Escape") {
      if (query()) setQuery("");
      else props.onClose?.();
      return;
    } else if (props.filterable && e.key === "Backspace") {
      setQuery((q) => q.slice(0, -1));
      setActive(null);
    } else if (props.filterable && e.key.length === 1 && !e.metaKey && !e.ctrlKey) {
      setQuery((q) => q + e.key);
      setActive(null);
    } else return;
    e.preventDefault();
  };

  return (
    <div
      ref={root}
      role="menu"
      aria-label={props.label}
      aria-activedescendant={activeId() ? `${base}-${activeId()}` : undefined}
      tabIndex={0}
      data-autofocus={props.onBack ? undefined : ""}
      data-submenu={props.onBack ? "" : undefined}
      class={cx(s.menu, props.class)}
      onKeyDown={onKeyDown}
      onFocus={() => setEntered(true)}
    >
      <Show when={props.filterable && query()}>
        <div class={s.query} aria-live="polite">
          {t("common.filter")} <span>{query()}</span>
        </div>
      </Show>
      <For each={visible()}>
        {(entry) => (
          <Switch>
            <Match when={entry.kind === "separator"}>
              <div class={s.separator} role="separator" />
            </Match>
            <Match when={entry.kind === "header"}>
              <div class={s.header}>{(entry as { label: string }).label}</div>
            </Match>
            <Match when={isItem(entry)}>
              {(() => {
                const item = entry as MenuItem;
                const inert = !!(item.disabled || item.comingSoon);
                return (
                  <div
                    id={`${base}-${item.id}`}
                    role={item.checked !== undefined ? "menuitemradio" : "menuitem"}
                    aria-checked={item.checked}
                    aria-disabled={inert || undefined}
                    aria-haspopup={item.submenu ? "menu" : undefined}
                    aria-expanded={item.submenu ? openSub() === item.id : undefined}
                    class={cx(
                      s.item,
                      !!item.subtitle && s.twoLine,
                      activeId() === item.id && s.active,
                      item.tone && s[item.tone],
                      item.checked && s.current,
                      inert && s.inert,
                    )}
                    onPointerMove={() => !inert && onRowMove(item)}
                    onClick={() => !inert && choose(item)}
                  >
                    <Show when={item.icon}>
                      <span class={s.icon}>{item.icon}</span>
                    </Show>
                    <span class={s.text}>
                      <span class={s.label}>{item.label}</span>
                      <Show when={item.subtitle}>
                        <span class={s.subtitle}>{item.subtitle}</span>
                      </Show>
                    </span>
                    {item.trailing}
                    <Show when={item.comingSoon}>
                      <ComingSoonPill />
                    </Show>
                    <Show when={item.shortcut}>
                      <Kbd keys={item.shortcut!} />
                    </Show>
                    <Show when={item.submenu}>
                      <svg class={s.chevron} width="12" height="12" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M5.2 3l4 4-4 4" />
                      </svg>
                      <Show when={openSub() === item.id}>
                        <div
                          ref={keepInWindow}
                          class={s.submenu}
                          onPointerMove={(e) => {
                            e.stopPropagation();
                            clearTimeout(hover);
                            hover = undefined;
                          }}
                          onClick={(e) => e.stopPropagation()}
                        >
                          <MenuLevel items={item.submenu!} label={item.label} onSelect={props.onSelect} onClose={props.onClose} onBack={leaveSub} />
                        </div>
                      </Show>
                    </Show>
                    <Show when={item.checked !== undefined}>
                      <span class={s.check}>
                        {/* A8: the check fades in/out, it does not jump. */}
                        <Swap key={!!item.checked} class={s.checkSwap}>
                          {() => (item.checked ? <CheckMenu color="var(--c-accent)" /> : null)}
                        </Swap>
                      </span>
                    </Show>
                  </div>
                );
              })()}
            </Match>
          </Switch>
        )}
      </For>
      <Show when={visible().length === 0}>
        <div class={s.empty}>{t("common.noMatches")}</div>
      </Show>
    </div>
  );
}

/** A submenu starts level with its row and moves up when the window ends first. */
function keepInWindow(el: HTMLElement) {
  onMount(() => {
    const rect = el.getBoundingClientRect();
    const over = rect.bottom + 8 - window.innerHeight;
    if (over > 0) el.style.marginTop = `${-over * (el.offsetHeight / rect.height)}px`;
  });
}

export type MenuPopoverProps = MenuProps & {
  open: boolean;
  onClose: () => void;
  anchor: PopoverAnchor;
  placement?: Placement;
  offset?: number;
  width?: number;
  material?: "glass" | "menu";
};

/** A Menu inside a glass Popover (Select, context menus, project switcher). */
export function MenuPopover(props: MenuPopoverProps) {
  return (
    <Popover
      open={props.open}
      onClose={props.onClose}
      anchor={props.anchor}
      placement={props.placement}
      offset={props.offset ?? 5}
      width={props.width}
      material={props.material ?? "glass"}
      role="menu"
      label={props.label}
    >
      <Menu
        items={props.items}
        onSelect={(id) => {
          props.onSelect(id);
          props.onClose();
        }}
        label={props.label}
        filterable={props.filterable}
        onClose={props.onClose}
      />
    </Popover>
  );
}
