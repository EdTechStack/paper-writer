/**
 * Data for the project-mode sidebar that later issues own: per-view counts
 * (Library 128, Citations 64, History v24), COLLECTIONS and OUTLINE. Issue 1
 * renders whatever is set here; Issues 2–4 fill it from their stores/events.
 *
 *   setProjectNav({ counts: { library: 128 }, collections: [...] });
 */
import { createStore } from "solid-js/store";
import type { OutlineChapter, OutlinePart } from "~/components/SidebarItem";
import type { ProjectView } from "./router";

export type SidebarCollection = {
  id: string;
  label: string;
  count?: number;
  /** CSS color for the dot; `null` = outlined ring ("To Read"). */
  color: string | null;
};

export type ProjectNavState = {
  counts: Partial<Record<ProjectView, string | number | null>>;
  collections: SidebarCollection[];
  outline: OutlineChapter[];
  /** Switched-on document parts before / after the chapters (Abstract …, Bibliography …). */
  partsBefore: OutlinePart[];
  partsAfter: OutlinePart[];
  /** Selected collection id (Library filter). */
  collection: string | null;
  /** Collection under a dragged paper (Library row drag, Issue 3). */
  dropTarget: string | null;
};

const [projectNav, setProjectNav] = createStore<ProjectNavState>({
  counts: {},
  collections: [],
  outline: [],
  partsBefore: [],
  partsAfter: [],
  collection: null,
  dropTarget: null,
});

export { projectNav, setProjectNav };

/** Callbacks for clicks in the contextual section (Library / Manuscript set these). */
export const projectNavHandlers: {
  onCollection?: (id: string) => void;
  onChapter?: (chapter: OutlineChapter) => void;
  onSection?: (chapter: OutlineChapter, index: number) => void;
  /** Right-click on a collection (Library: Rename, Color, Delete). */
  onCollectionMenu?: (id: string, e: MouseEvent) => void;
  /** "+" on the COLLECTIONS header (Library: New collection). */
  onNewCollection?: (anchor: HTMLElement) => void;
  /** Click on a document part; `file` = index of a language sub-row. */
  onPart?: (part: OutlinePart, file?: number) => void;
  /** Right-click on a chapter (Manuscript: Rename, Set target, Done, Move, Delete). */
  onChapterMenu?: (chapter: OutlineChapter, e: MouseEvent) => void;
  /** Pointer-down on a chapter row (Manuscript: drag to reorder). `row` = the row element. */
  onChapterPointerDown?: (chapter: OutlineChapter, e: PointerEvent, row: HTMLElement) => void;
} = {};
