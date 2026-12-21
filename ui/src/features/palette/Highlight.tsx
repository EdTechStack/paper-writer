import { For } from "solid-js";
import { iconByName, type IconComponent } from "~/design/icons";
import {
  BookOpen,
  Books,
  Doc,
  Grid,
  Import,
  Info,
  PencilAlt,
  PlusMenu,
  SidebarLeft,
  SidebarRight,
  Template,
} from "~/design/icons";

/**
 * Split `text` into matched / unmatched runs. `matches` are code-point indices
 * (nucleo `Utf32String`), so iterate by code point, not UTF-16 unit.
 */
export function matchRuns(text: string, matches: readonly number[]): Array<{ text: string; hit: boolean }> {
  const chars = Array.from(text);
  if (matches.length === 0) return [{ text, hit: false }];
  const set = new Set(matches);
  const runs: Array<{ text: string; hit: boolean }> = [];
  chars.forEach((ch, i) => {
    const hit = set.has(i);
    const last = runs[runs.length - 1];
    if (last && last.hit === hit) last.text += ch;
    else runs.push({ text: ch, hit });
  });
  return runs;
}

export function Matched(props: { text: string; matches: readonly number[]; class?: string }) {
  return (
    <For each={matchRuns(props.text, props.matches)}>
      {(r) => (r.hit ? <b class={props.class}>{r.text}</b> : r.text)}
    </For>
  );
}

/** Icon names Rust sends that differ from the `~/design/icons` names. */
const ALIASES: Record<string, IconComponent> = {
  plus: PlusMenu,
  folder: Import,
  library: Books,
  reading: BookOpen,
  pen: PencilAlt,
  title: Template,
  sidebar: SidebarLeft,
  "sidebar-right": SidebarRight,
  info: Info,
  grid: Grid,
};

export function paletteIcon(name: string | null | undefined): IconComponent {
  return (name && (ALIASES[name] ?? iconByName(name))) || Doc;
}
