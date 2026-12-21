/**
 * Reading queue data kept per project (owner review 4): coming back from the
 * reader paints the last queue, its selected paper, "Show all" and the scroll
 * offset from memory. The view still refetches quietly over it, because the
 * reader updates progress without an event.
 */
import type { CollectionDto, ReadingQueue } from "~/ipc/client";

export type ReadingSnapshot = {
  queue: ReadingQueue;
  collections: CollectionDto[];
  selected: string | null;
  showAll: boolean;
  scrollTop: number;
};

const snapshots = new Map<string, ReadingSnapshot>();
const MAX_READING_SNAPSHOTS = 6;

export function readingSnapshot(projectId: string): ReadingSnapshot | undefined {
  const s = snapshots.get(projectId);
  if (!s) return undefined;
  snapshots.delete(projectId);
  snapshots.set(projectId, s);
  return s;
}

export function rememberReadingQueue(projectId: string, queue: ReadingQueue, collections: CollectionDto[]) {
  const prev = snapshots.get(projectId);
  setSnapshot(projectId, {
    queue,
    collections,
    selected: prev?.selected ?? null,
    showAll: prev?.showAll ?? false,
    scrollTop: prev?.scrollTop ?? 0,
  });
}

export function rememberReadingCollections(projectId: string, collections: CollectionDto[]) {
  const prev = snapshots.get(projectId);
  if (!prev) return;
  setSnapshot(projectId, { ...prev, collections });
}

export function rememberReadingView(projectId: string, view: { selected?: string | null; showAll?: boolean }) {
  const prev = snapshots.get(projectId);
  if (!prev) return;
  setSnapshot(projectId, { ...prev, ...view });
}

export function rememberReadingScroll(projectId: string, scrollTop: number) {
  const prev = snapshots.get(projectId);
  if (!prev) return;
  setSnapshot(projectId, { ...prev, scrollTop });
}

function setSnapshot(projectId: string, snap: ReadingSnapshot) {
  snapshots.delete(projectId);
  snapshots.set(projectId, snap);
  while (snapshots.size > MAX_READING_SNAPSHOTS) {
    snapshots.delete(snapshots.keys().next().value!);
  }
}

/** Tests. */
export function resetReadingStoreForTests() {
  snapshots.clear();
}
