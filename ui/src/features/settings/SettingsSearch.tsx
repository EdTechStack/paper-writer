/**
 * Searchable settings building blocks. Panes are written with `SPane` /
 * `SSection` / `SRow`; with an empty query they render like plain
 * `SettingsSection` / `SettingsRow`. While searching, every pane is mounted,
 * rows that don't match are hidden (kept mounted so groups can count them),
 * sections/panes without hits collapse, and matched characters are marked.
 *
 * Later issues add their own panes with the same blocks; rows only need a
 * plain-text `title` / `subtitle` (or `searchText`) to be searchable.
 */
import {
  createContext,
  createMemo,
  createSignal,
  For,
  onCleanup,
  Show,
  useContext,
  type Accessor,
  type JSX,
  untrack,
} from "solid-js";
import { SettingsRow, SettingsSection } from "~/components";
import { highlightRuns, matchRow, type FieldMatch } from "./fuzzy";
import s from "./SettingsPanel.module.css";

type Group = { register: (visible: Accessor<boolean>) => void };

function createGroup() {
  const [members, setMembers] = createSignal<Accessor<boolean>[]>([]);
  const group: Group = {
    register(v) {
      setMembers((m) => [...m, v]);
      onCleanup(() => setMembers((m) => m.filter((x) => x !== v)));
    },
  };
  const count = () => members().filter((m) => m()).length;
  return { group, count };
}

type RootCtx = {
  query: Accessor<string>;
  /** Visible leaf rows per pane id (search result counts, nav dimming). */
  registerLeaf: (pane: string, visible: Accessor<boolean>) => void;
};

const Root = createContext<RootCtx>({ query: () => "", registerLeaf: () => {} });
const GroupCtx = createContext<Group | null>(null);
const PaneCtx = createContext<string>("");

export function useSettingsQuery(): Accessor<string> {
  return useContext(Root).query;
}

/** Owns the query and counts matching rows (per pane and in total). */
export function createSettingsSearch(query: Accessor<string>) {
  const [leaves, setLeaves] = createSignal<Array<{ pane: string; visible: Accessor<boolean> }>>([]);
  const ctx: RootCtx = {
    query,
    registerLeaf(pane, visible) {
      const entry = { pane, visible };
      setLeaves((l) => [...l, entry]);
      onCleanup(() => setLeaves((l) => l.filter((x) => x !== entry)));
    },
  };
  const visibleLeaves = createMemo(() => leaves().filter((l) => l.visible()));
  return {
    total: () => visibleLeaves().length,
    hitsIn: (pane: string) => visibleLeaves().filter((l) => l.pane === pane).length,
    Provider: (props: { children: JSX.Element }) => (
      <Root.Provider value={ctx}>{props.children}</Root.Provider>
    ),
  };
}

/** Marks matched characters (yellow text highlight). */
export function Hl(props: { text: string; indices?: readonly number[] }) {
  return (
    <For each={highlightRuns(props.text, props.indices ?? [])}>
      {(r) => (r.hit ? <mark class={s.mark}>{r.text}</mark> : r.text)}
    </For>
  );
}

/** A pane's content; hidden while searching if none of its rows match. */
export function SPane(props: { id: string; children: JSX.Element }) {
  const query = useSettingsQuery();
  const { group, count } = createGroup();
  const visible = () => !query().trim() || count() > 0;
  const id = untrack(() => props.id); // a pane's id never changes
  return (
    <PaneCtx.Provider value={id}>
      <GroupCtx.Provider value={group}>
        <div class={s.paneBody} style={{ display: visible() ? undefined : "none" }}>
          {props.children}
        </div>
      </GroupCtx.Provider>
    </PaneCtx.Provider>
  );
}

/** Section eyebrow + rows (10A "APPEARANCE"); collapses while searching if empty. */
export function SSection(props: { title: string; children: JSX.Element }) {
  const query = useSettingsQuery();
  const parent = useContext(GroupCtx);
  const { group, count } = createGroup();
  const visible = () => !query().trim() || count() > 0;
  parent?.register(visible);
  return (
    <GroupCtx.Provider value={group}>
      <div style={{ display: visible() ? undefined : "none" }}>
        <SettingsSection title={props.title}>{props.children}</SettingsSection>
      </div>
    </GroupCtx.Provider>
  );
}

export type SRowProps = {
  title: string;
  /** Plain subtitle (searchable, highlighted). */
  subtitle?: string;
  /** Rich subtitle shown instead of `subtitle` when it has no highlighted match (e.g. mono `@`). */
  richSubtitle?: JSX.Element;
  /** Extra searchable words that are not displayed (synonyms). */
  keywords?: string;
  /** Leading control before the title (option radios in Settings › LaTeX). */
  leading?: JSX.Element;
  /** Inline mark in the title line, before its text (update state dot or spinner). */
  badge?: JSX.Element;
  /** `danger` = red title (update check failed). */
  tone?: "danger";
  control?: JSX.Element;
  /** Inline error under the subtitle (red), e.g. after a rolled-back change. */
  error?: string | null;
  /** Extra line(s) under the subtitle (status, progress). */
  detail?: JSX.Element;
  /** Extra class on the row (e.g. `s.blockRow` for a row whose detail is a block such as a picker). */
  rowClass?: string;
};

/** Searchable `SettingsRow` (title 13 + subtitle 12 muted + trailing control). */
export function SRow(props: SRowProps) {
  const root = useContext(Root);
  const pane = useContext(PaneCtx);
  const parent = useContext(GroupCtx);
  const match = createMemo<FieldMatch | null>(() => {
    const q = root.query().trim();
    if (!q) return { title: [], subtitle: [] };
    const m = matchRow(q, props.title, props.subtitle ?? "");
    if (m || !props.keywords) return m;
    return matchRow(q, props.keywords) ? { title: [], subtitle: [] } : null;
  });
  const visible = () => match() !== null;
  // Groups store the accessor and read it reactively.
  // eslint-disable-next-line solid/reactivity
  parent?.register(visible);
  // eslint-disable-next-line solid/reactivity
  root.registerLeaf(pane, visible);

  const subtitle = () => {
    const m = match();
    const hasSub = props.subtitle !== undefined || props.richSubtitle !== undefined;
    if (!hasSub && !props.error && !props.detail) return undefined;
    const showPlain = props.subtitle !== undefined && (!props.richSubtitle || (m?.subtitle.length ?? 0) > 0);
    return (
      <>
        <Show when={hasSub}>
          <span class={s.subLine}>
            {showPlain ? <Hl text={props.subtitle!} indices={m?.subtitle} /> : props.richSubtitle}
          </span>
        </Show>
        <Show when={props.detail}>
          <span class={s.subLine}>{props.detail}</span>
        </Show>
        <Show when={props.error}>
          <span class={s.rowError} role="alert">
            {props.error}
          </span>
        </Show>
      </>
    );
  };

  return (
    <div class={props.leading ? s.withLeading : undefined}>
      <Show when={props.leading}>
        <span class={s.leading}>{props.leading}</span>
      </Show>
      <SettingsRow
        class={`${s.row}${visible() ? "" : ` ${s.hidden}`}${props.rowClass ? ` ${props.rowClass}` : ""}`}
        title={
          <>
            <span class={s.badge}>{props.badge}</span>
            <span class={props.tone === "danger" ? s.dangerTitle : undefined}>
              <Hl text={props.title} indices={match()?.title} />
            </span>
          </>
        }
        subtitle={subtitle()}
        control={props.control}
      />
    </div>
  );
}
