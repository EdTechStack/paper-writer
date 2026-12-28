/**
 * Searchable settings building blocks. Panes are written with `SPane` /
 * `SSection` / `SRow`; with an empty query they render like plain
 * `SettingsSection` / `SettingsRow`. While searching, every pane is mounted,
 * rows that don't match are hidden (kept mounted so groups can count them),
 * sections/panes without hits collapse, and matched characters are marked.
 *
 * Issue 13: each result also says its page (`SPane label`), and every leaf
 * carries the page's hidden words (`SPane keywords`: old page names and
 * everyday synonyms), so "sync", "Library & PDFs", "deadline" or "German"
 * find the right rows. `SBlock` is the same leaf for a custom panel that is
 * not a plain `SettingsRow` (Backup's "Only on this Mac" and "Advanced").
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
import { cx } from "~/components/lib/overlay";
import { highlightRuns, matchFields, type FieldMatch } from "./fuzzy";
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

type PaneInfo = { id: string; label: string; keywords: string };

const Root = createContext<RootCtx>({ query: () => "", registerLeaf: () => {} });
const GroupCtx = createContext<Group | null>(null);
const PaneCtx = createContext<PaneInfo>({ id: "", label: "", keywords: "" });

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

/** Shared leaf matching: title, subtitle, own keywords + page words and label. */
function useLeafMatch(
  title: string,
  subtitle: string | undefined,
  keywords: string | undefined,
  searchSubtitle?: string,
) {
  const root = useContext(Root);
  const pane = useContext(PaneCtx);
  const parent = useContext(GroupCtx);
  const searching = () => root.query().trim().length > 0;
  const match = createMemo<FieldMatch | null>(() => {
    const q = root.query().trim();
    if (!q) return { title: [], subtitle: [] };
    const extra = [keywords ?? "", pane.keywords, pane.label, searchSubtitle ?? ""].filter(Boolean).join(" ");
    return matchFields(q, title, subtitle ?? "", extra);
  });
  const visible = () => match() !== null;
  // Groups store the accessor and read it reactively.
  // eslint-disable-next-line solid/reactivity
  parent?.register(visible);
  // eslint-disable-next-line solid/reactivity
  root.registerLeaf(pane.id, visible);
  return { match, visible, searching, pane };
}

/** A pane's content; hidden while searching if none of its rows match. */
export function SPane(props: { id: string; label?: string; keywords?: string; children: JSX.Element }) {
  const query = useSettingsQuery();
  const { group, count } = createGroup();
  const visible = () => !query().trim() || count() > 0;
  const searching = () => query().trim().length > 0;
  const info = untrack<PaneInfo>(() => ({
    id: props.id,
    label: props.label ?? props.id,
    keywords: props.keywords ?? "",
  }));
  return (
    <PaneCtx.Provider value={info}>
      <GroupCtx.Provider value={group}>
        <div
          class={cx(s.paneBody, searching() && s.paneBodySearch)}
          style={{ display: visible() ? undefined : "none" }}
        >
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
  const searching = () => query().trim().length > 0;
  parent?.register(visible);
  return (
    <GroupCtx.Provider value={group}>
      <div style={{ display: visible() ? undefined : "none" }}>
        <Show
          when={!searching()}
          fallback={<div class={s.searchRows}>{props.children}</div>}
        >
          <SettingsSection title={props.title}>{props.children}</SettingsSection>
        </Show>
      </div>
    </GroupCtx.Provider>
  );
}

export type SRowProps = {
  title: string;
  /** Plain subtitle (searchable, highlighted). */
  subtitle?: string;
  /** Shorter result line while searching (20M: "New projects start in it."). */
  searchSubtitle?: string;
  /** Rich subtitle shown instead of `subtitle` when it has no highlighted match (e.g. mono `@`). */
  richSubtitle?: JSX.Element;
  /** Extra searchable words that are not displayed (synonyms, everyday words). */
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
  const { match, visible, searching, pane } = useLeafMatch(
    props.title,
    props.subtitle,
    props.keywords,
    props.searchSubtitle,
  );

  const subtitle = () => {
    const m = match();
    const plain = searching() && props.searchSubtitle !== undefined ? props.searchSubtitle : props.subtitle;
    const hasSub = plain !== undefined || props.richSubtitle !== undefined;
    if (!hasSub && !props.error && !props.detail) return undefined;
    const showPlain = plain !== undefined && (!props.richSubtitle || (m?.subtitle.length ?? 0) > 0);
    return (
      <>
        <Show when={hasSub}>
          <span class={s.subLine}>
            {showPlain ? <Hl text={plain!} indices={m?.subtitle} /> : props.richSubtitle}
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

  const row = () => (
    <SettingsRow
      class={cx(
        s.row,
        !visible() && s.hidden,
        searching() && s.resultRow,
        props.rowClass,
      )}
      title={
        <>
          <Show when={searching()}>
            <span class={s.resultPage} data-result-page={pane.label}>
              {pane.label}
            </span>
          </Show>
          <span class={s.badge}>{props.badge}</span>
          <span class={props.tone === "danger" ? s.dangerTitle : undefined}>
            <Hl text={props.title} indices={match()?.title} />
          </span>
        </>
      }
      subtitle={subtitle()}
      control={props.control}
    />
  );

  // Only rows with a leading control need a wrapper. Without it, the
  // SettingsRow is a real sibling in `.rows` / `.searchRows`, so the last
  // VISIBLE row can drop its bottom line.
  return (
    <Show when={props.leading} fallback={row()}>
      <div class={cx(s.withLeading, !visible() && s.hidden)}>
        <span class={s.leading}>{props.leading}</span>
        {row()}
      </div>
    </Show>
  );
}

/**
 * Searchable wrapper for a panel that is not a plain SettingsRow (Backup's
 * "Only on this Mac", "Advanced"). It matches and hides like `SRow`; while
 * searching it carries its page name above the panel.
 */
export function SBlock(props: {
  title: string;
  subtitle?: string;
  keywords?: string;
  class?: string;
  children: JSX.Element;
}) {
  const { visible, searching, pane } = useLeafMatch(props.title, props.subtitle, props.keywords);
  return (
    <div class={cx(!visible() && s.hidden, props.class)}>
      <Show when={searching()}>
        <div class={s.resultPage} data-result-page={pane.label}>
          {pane.label}
        </div>
      </Show>
      {props.children}
    </div>
  );
}
