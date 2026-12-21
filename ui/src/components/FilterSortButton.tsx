import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Check, Filter } from "~/design/icons";
import { IconButton } from "./IconButton";
import { Popover } from "./Popover";
import { cx } from "./lib/overlay";
import s from "./FilterSortButton.module.css";

export type FilterSortOption = {
  value: string;
  label: string;
  /** Shown at the trailing edge (Show sections). Sort rows have none. */
  count?: number;
};

export type FilterSortSection = {
  id: string;
  /** "Show" / "Sort by". */
  label: string;
  value: string;
  options: readonly FilterSortOption[];
  onChange: (value: string) => void;
};

export type FilterSortButtonProps = {
  /** First section = Show (its first option is "All"), second = Sort by. */
  sections: readonly FilterSortSection[];
  /**
   * Sections that turn the button on when their value is not the first option
   * (default: the first section only, so a Sort section never fills it).
   */
  filters?: readonly string[];
  /** Accessible name / tooltip. */
  label?: string;
  /** Controlled open state (deep link 01K); omit for internal state. */
  open?: boolean;
  /** Override the on state (sort-only menus have no Show section to derive it from). */
  active?: boolean;
  onOpenChange?: (open: boolean) => void;
  class?: string;
};

/** A filter value other than its first ("All") fills the button (05a rule 4). */
export function filterSortActive(sections: readonly FilterSortSection[], filters?: readonly string[]): boolean {
  const ids = filters ?? (sections[0] ? [sections[0].id] : []);
  return sections.some(
    (section) =>
      ids.includes(section.id) && !!section.options.length && section.value !== section.options[0]!.value,
  );
}

type Opener = { open: () => void; live: () => boolean };
const openers = new Set<Opener>();
let openPending = false;

/** Open the mounted filter & sort menu once (deep link 01K), without a toolbar prop. */
export function requestFilterSortMenu() {
  for (const opener of [...openers].reverse()) {
    if (!opener.live()) continue;
    opener.open();
    return;
  }
  openPending = true;
}

export type FilterSortSubtitle = {
  /** Active Show label; omit when "All" is selected. */
  filter?: string;
  /** Count for the active Show filter. */
  count?: number;
  /** Total for the first ("All") option. */
  total?: number;
  /** Item noun, plural ("papers", "notes"). */
  noun: string;
  /** Lower-case sort label ("newest first"). */
  sort?: string;
};

/**
 * Toolbar subtitle for a filter & sort screen:
 * "Unread · 34 of 128 papers · newest first".
 */
export function filterSortSubtitle(parts: FilterSortSubtitle): string {
  const amount = parts.filter ? (parts.count ?? parts.total) : (parts.total ?? parts.count);
  const items = amount === undefined ? parts.noun : `${amount.toLocaleString("en-US")} ${parts.noun}`;
  const head = parts.filter
    ? parts.total !== undefined && parts.count !== undefined
      ? `${parts.filter} · ${parts.count.toLocaleString("en-US")} of ${parts.total.toLocaleString("en-US")} ${parts.noun}`
      : `${parts.filter} · ${items}`
    : items;
  return parts.sort ? `${head} · ${parts.sort}` : head;
}

/**
 * One 30 px white circle that opens the Show / Sort by menu (05a rule 4,
 * board C8). The first section is the Show filter: any value but its first
 * option turns the button on. The view writes the subtitle with
 * `filterSortSubtitle`.
 */
export function FilterSortButton(props: FilterSortButtonProps) {
  const [internal, setInternal] = createSignal(false);
  const open = () => props.open ?? internal();
  const setOpen = (value: boolean) => {
    if (props.open === undefined) setInternal(value);
    props.onOpenChange?.(value);
  };
  let anchor!: HTMLButtonElement;
  const name = () => props.label ?? "Filter & sort";
  onMount(() => {
    const opener: Opener = { open: () => setInternal(true), live: () => anchor.isConnected };
    openers.add(opener);
    if (openPending && opener.live()) {
      openPending = false;
      opener.open();
    }
    onCleanup(() => openers.delete(opener));
  });

  return (
    <>
      <IconButton
        ref={anchor}
        variant="control"
        label={name()}
        on={props.active ?? filterSortActive(props.sections, props.filters)}
        icon={<Filter size={16} />}
        aria-haspopup="menu"
        aria-expanded={open()}
        class={props.class}
        onClick={() => setOpen(!open())}
      />
      <Popover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={() => anchor}
        width={240}
        material="plain"
        autoFocus={false}
        role="menu"
        label={name()}
        class={s.menu}
      >
        <For each={props.sections}>
          {(section, index) => (
            <>
              <Show when={index() > 0}>
                <div class={s.divider} role="separator" />
              </Show>
              <div class={s.heading}>{section.label}</div>
              <For each={section.options}>
                {(option) => {
                  const checked = () => option.value === section.value;
                  return (
                    <button
                      type="button"
                      role="menuitemradio"
                      aria-checked={checked()}
                      class={cx(s.row, checked() && s.current)}
                      onClick={() => {
                        section.onChange(option.value);
                        setOpen(false);
                      }}
                    >
                      <span class={s.check}>
                        <Show when={checked()}>
                          <Check size={14} />
                        </Show>
                      </span>
                      <span class={s.label}>{option.label}</span>
                      <Show when={option.count !== undefined}>
                        <span class={s.count}>{(option.count ?? 0).toLocaleString("en-US")}</span>
                      </Show>
                    </button>
                  );
                }}
              </For>
            </>
          )}
        </For>
      </Popover>
    </>
  );
}
