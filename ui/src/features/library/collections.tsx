import { t } from "~/i18n";
/**
 * Sidebar COLLECTIONS actions (issue §3): right-click menu (Rename…, color,
 * Delete), "+ New collection" on the section header, and the "Add to
 * collection" menu of the batch bar. One always-mounted overlay host.
 */
import { createSignal } from "solid-js";
import { MenuPopover, toast, type MenuEntry } from "~/components";
import type { Rect } from "~/components/lib/position";

type Anchor = HTMLElement | Rect;
import { call, commands } from "~/ipc/client";
import { PromptPopover, type PromptSpec } from "~/features/write/PromptPopover";
import { setProjectNav } from "~/shell/projectNav";
import { COLLECTION_COLORS, nextCollectionColor, uniqueName } from "./model";
import { bumpTick, collections, patchCollections, refreshNav } from "./store";

type MenuState = { projectId: string; id: string; anchor: Anchor };
type PickState = { anchor: Anchor; projectId: string; onPick: (collectionId: string) => void };

const [menu, setMenu] = createSignal<MenuState | null>(null);
const [pick, setPick] = createSignal<PickState | null>(null);
const [prompt, setPrompt] = createSignal<PromptSpec | null>(null);

const COLOR_NAMES: Record<string, string> = {
  "#2F6BEB": "Blue",
  "#7FA3F2": "Light blue",
  "#B9CBF7": "Pale blue",
  "#5B7FD6": "Indigo",
  "#8E9BB8": "Slate",
  "#6FA8A0": "Teal",
  "#B79BD6": "Lavender",
  "#A1A1A6": "Gray",
};

const pointAt = (e: MouseEvent): Anchor => ({ x: e.clientX, y: e.clientY, width: 0, height: 0 });

export function openCollectionMenu(projectId: string, id: string, e: MouseEvent) {
  setMenu({ projectId, id, anchor: pointAt(e) });
}

/** "+ New collection" (sidebar header, batch bar menu). Resolves with the new id. */
export function openNewCollection(projectId: string, anchor: Anchor, then?: (id: string) => void) {
  const list = collections[projectId] ?? [];
  setPrompt({
    title: "New collection",
    placeholder: "Name",
    initial: uniqueName("New Collection", list.map((c) => c.name)),
    confirm: "Create",
    anchor,
    submit: async (name) => {
      if (!name) return "Give the collection a name.";
      const r = await call(commands.libraryCollectionCreate(projectId, name, nextCollectionColor(list.map((c) => c.color))));
      if (!r.ok) return r.error.message;
      patchCollections(projectId, (l) => [...l.filter((c) => !c.queue), r.data, ...l.filter((c) => c.queue)]);
      void refreshNav(projectId);
      then?.(r.data.id);
      return null;
    },
  });
}

/** Batch bar "Add to collection": pick a collection (or create one). */
export function openCollectionPicker(projectId: string, anchor: Anchor, onPick: (collectionId: string) => void) {
  setPick({ projectId, anchor, onPick });
}

async function rename(m: MenuState) {
  const c = (collections[m.projectId] ?? []).find((x) => x.id === m.id);
  if (!c) return;
  setPrompt({
    title: "Rename collection",
    initial: c.name,
    confirm: "Rename",
    anchor: m.anchor,
    submit: async (name) => {
      if (!name) return "Give the collection a name.";
      if (name === c.name) return null;
      patchCollections(m.projectId, (l) => l.map((x) => (x.id === c.id ? { ...x, name } : x)));
      const r = await call(commands.libraryCollectionUpdate(m.projectId, c.id, name, null));
      if (!r.ok) {
        patchCollections(m.projectId, (l) => l.map((x) => (x.id === c.id ? { ...x, name: c.name } : x)));
        return r.error.message;
      }
      bumpTick(m.projectId);
      return null;
    },
  });
}

async function recolor(m: MenuState, color: string) {
  const c = (collections[m.projectId] ?? []).find((x) => x.id === m.id);
  if (!c) return;
  patchCollections(m.projectId, (l) => l.map((x) => (x.id === c.id ? { ...x, color } : x)));
  const r = await call(commands.libraryCollectionUpdate(m.projectId, c.id, null, color));
  if (!r.ok) {
    patchCollections(m.projectId, (l) => l.map((x) => (x.id === c.id ? { ...x, color: c.color } : x)));
    toast.show({ title: "Couldn’t change the color", meta: r.error.message, tone: "error" });
  }
}

async function remove(m: MenuState) {
  const c = (collections[m.projectId] ?? []).find((x) => x.id === m.id);
  if (!c) return;
  const before = collections[m.projectId] ?? [];
  patchCollections(m.projectId, (l) => l.filter((x) => x.id !== c.id));
  setProjectNav("collection", (cur) => (cur === c.id ? null : cur));
  const r = await call(commands.libraryCollectionDelete(m.projectId, c.id));
  if (!r.ok) {
    patchCollections(m.projectId, () => before);
    toast.show({ title: "Couldn’t delete the collection", meta: r.error.message, tone: "error" });
    return;
  }
  bumpTick(m.projectId);
  toast.show({ title: `Deleted “${c.name}”`, meta: "Its papers stay in the library." });
}

const Dot = (props: { color: string }) => (
  <span style={{ display: "inline-block", width: "8px", height: "8px", "border-radius": "4px", background: props.color }} />
);

function menuItems(m: MenuState): MenuEntry[] {
  const c = (collections[m.projectId] ?? []).find((x) => x.id === m.id);
  if (!c) return [];
  const items: MenuEntry[] = [{ id: "rename", label: "Rename…" }];
  if (!c.queue) {
    items.push({ kind: "separator" }, { kind: "header", label: "Color" });
    for (const color of COLLECTION_COLORS)
      items.push({ id: `color:${color}`, label: COLOR_NAMES[color] ?? color, icon: <Dot color={color} />, checked: c.color?.toUpperCase() === color });
    items.push({ kind: "separator" }, { id: "delete", label: "Delete Collection", tone: "danger" });
  }
  return items;
}

/** Always-mounted host (registered as an overlay). */
export function CollectionOverlays() {
  return (
    <>
      <MenuPopover
        open={!!menu()}
        onClose={() => setMenu(null)}
        anchor={menu()?.anchor}
        placement="bottom-start"
        width={220}
        label={t("research.collection")}
        items={menu() ? menuItems(menu()!) : []}
        onSelect={(id) => {
          const m = menu();
          if (!m) return;
          if (id === "rename") void rename(m);
          else if (id === "delete") void remove(m);
          else if (id.startsWith("color:")) void recolor(m, id.slice(6));
        }}
      />
      <MenuPopover
        open={!!pick()}
        onClose={() => setPick(null)}
        anchor={pick()?.anchor}
        placement="top"
        width={240}
        label={t("research.addToCollection")}
        items={
          pick()
            ? [
                ...(collections[pick()!.projectId] ?? []).map((c) => ({
                  id: c.id,
                  label: c.name,
                  icon: c.queue ? <Dot color="transparent" /> : <Dot color={c.color ?? "var(--c-accent)"} />,
                })),
                { kind: "separator" as const },
                { id: "__new", label: "New Collection…", tone: "accent" as const },
              ]
            : []
        }
        onSelect={(id) => {
          const p = pick();
          if (!p) return;
          if (id === "__new") openNewCollection(p.projectId, p.anchor, p.onPick);
          else p.onPick(id);
        }}
      />
      <PromptPopover spec={prompt()} onClose={() => setPrompt(null)} />
    </>
  );
}
