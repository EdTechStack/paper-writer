/**
 * Folder pane (Issue 2b §B4, Paper 03F): the project tree in the Manuscript's
 * right pane. Single click selects, double-click (↩) opens through `editorNav`
 * (the editor decides text editor vs. file viewer), Space Quick Look, ⌫ Move to
 * Trash (the only confirmation). Context menu: Open, New file, New folder,
 * Rename (inline, Finder-like), Reveal in Finder, Move to Trash. Image drops
 * from Finder copy into `figures/` (or the folder under the pointer). Live
 * updates from `fs://changed` / `outline://changed` keep expansion and selection.
 */
import { batch, createEffect, createMemo, createResource, createSignal, For, on, onCleanup, onMount, Show, untrack, type JSX } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { t, tn } from "~/i18n";
import { Button } from "~/components/Button";
import { IconButton } from "~/components/IconButton";
import { Menu, type MenuEntry } from "~/components/Menu";
import { Popover } from "~/components/Popover";
import { toast } from "~/components/Toast";
import { createPresence } from "~/components/lib/presence";
import { createId, cx } from "~/components/lib/overlay";
import type { Rect } from "~/components/lib/position";
import { move, setInstant } from "~/design/motion";
import { editorNav, openFile, type RightPaneProps } from "~/features/write/seams";
import { writeSession } from "~/features/write/session";
import { call, commands, events, inTauri, type FileNode } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { isMac } from "~/lib/platform";
import { setFolderApi } from "./api";
import { subscribeFileDrops } from "./dragDrop";
import { ExportSmall } from "~/design/icons";
import { Disclosure, FileKindIcon, RevealInFinder } from "./icons";
import {
  baseName,
  dropDir,
  findNode,
  folderPaths,
  isImportable,
  joinPath,
  loadExpanded,
  parentOf,
  saveExpanded,
  sortNodes,
  stemRange,
  targetDir,
  tildify,
  treeKey,
  untitledName,
  validateName,
  visibleRows,
  type TreeKey,
} from "./model";
import s from "./FolderPane.module.css";

type Editing = { kind: "rename"; path: string } | { kind: "new"; dir: string; isDir: boolean; name: string };
type MenuState = { target: string | null; at: Rect };

const TREE_KEYS = new Set<string>(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"]);
const REFETCH_DEBOUNCE_MS = 120;

const sameProject = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

export function FolderPane(props: RightPaneProps) {
  // The Manuscript view is keyed by project, so the pane never changes projects.
  const pid = untrack(() => props.projectId);
  const base = createId("folder");
  const [state, setState] = createStore<{ nodes: FileNode[] }>({ nodes: [] });
  const [loaded, setLoaded] = createSignal(false);
  const [failed, setFailed] = createSignal<string | null>(null);
  const [expanded, setExpandedSet] = createSignal<Set<string>>(loadExpanded(pid));
  const [selected, setSelected] = createSignal<string | null>(null);
  const [editing, setEditing] = createSignal<Editing | null>(null);
  const [menu, setMenu] = createSignal<MenuState | null>(null);
  /** The last opened menu (stays rendered while the popover exits). */
  const [menuShown, setMenuShown] = createSignal<MenuState | null>(null);
  const [trash, setTrashRaw] = createSignal<string | null>(null);
  /** The last trash target (the confirmation keeps its text while it exits). */
  const [trashShown, setTrashShown] = createSignal<string | null>(null);
  const setTrash = (path: string | null) => {
    if (path) setTrashShown(path);
    setTrashRaw(path);
  };
  const [trashing, setTrashing] = createSignal(false);
  /** Folder a Finder drag would land in (`""` = the pane, no `figures/` row yet). */
  const [dropTarget, setDropTarget] = createSignal<string | null>(null);
  const rowEls = new Map<string, HTMLElement>();
  let treeEl!: HTMLDivElement;
  let paneEl!: HTMLDivElement;
  /** Only folders the user just toggled animate (not the initial render or refetches). */
  let lastToggled: string | null = null;

  const nodes = () => state.nodes;
  const visible = createMemo(() => visibleRows(state.nodes, expanded()));
  const openPath = () => {
    const f = openFile();
    return f && sameProject(f.projectId, pid) ? f.path : null;
  };

  // ── Data ─────────────────────────────────────────────────────────────────
  let seq = 0;
  async function load() {
    const n = ++seq;
    const r = await call(commands.filesTree(pid));
    if (n !== seq) return;
    batch(() => {
      if (r.ok) {
        setState("nodes", reconcile(sortNodes(r.data), { key: "path", merge: false }));
        setFailed(null);
        const sel = untrack(selected);
        if (sel && !findNode(r.data, sel)) setSelected(null);
        // Forget expansion of folders that no longer exist (renamed/trashed).
        const folders = folderPaths(r.data);
        const exp = untrack(expanded);
        if ([...exp].some((p) => !folders.has(p) && p !== "chapters")) {
          setExpanded(new Set([...exp].filter((p) => folders.has(p) || p === "chapters")));
        }
      } else setFailed(r.error.message);
      setLoaded(true);
    });
  }

  let refetchTimer: ReturnType<typeof setTimeout> | undefined;
  const scheduleRefetch = () => {
    clearTimeout(refetchTimer);
    refetchTimer = setTimeout(() => void load(), REFETCH_DEBOUNCE_MS);
  };

  onMount(() => {
    void load();
    const subs = [
      events.fsChanged.listen((e) => {
        if (sameProject(e.payload.project_id, pid)) scheduleRefetch();
      }),
      events.outlineChanged.listen((e) => {
        if (sameProject(e.payload.project_id, pid)) scheduleRefetch();
      }),
    ];
    onCleanup(() => {
      clearTimeout(refetchTimer);
      for (const sub of subs) sub.then((u) => u()).catch(() => {});
    });
    for (const sub of subs) sub.catch(() => {});
  });

  useScreenReady(loaded);

  // ── Expansion ────────────────────────────────────────────────────────────
  function setExpanded(next: Set<string>) {
    setExpandedSet(next);
    saveExpanded(pid, next);
  }
  function setOpen(path: string, open: boolean) {
    const cur = expanded();
    if (cur.has(path) === open) return;
    lastToggled = path;
    const next = new Set(cur);
    if (open) next.add(path);
    else {
      next.delete(path);
      // Collapsing a folder with the selection inside selects the folder (Finder).
      const sel = selected();
      if (sel?.startsWith(`${path}/`)) setSelected(path);
    }
    setExpanded(next);
  }
  const toggle = (path: string) => setOpen(path, !expanded().has(path));

  // ── Selection ────────────────────────────────────────────────────────────
  function select(path: string | null, reveal = false) {
    setSelected(path);
    if (path && reveal) queueMicrotask(() => rowEls.get(path)?.scrollIntoView?.({ block: "nearest" }));
  }

  // ── Actions ──────────────────────────────────────────────────────────────
  const fail = (title: string, message: string) => toast.show({ title, meta: message, tone: "error" });

  function open(path: string) {
    const node = findNode(nodes(), path);
    if (!node) return;
    if (node.is_dir) toggle(path);
    else void editorNav.open({ path });
  }

  async function quickLook(path: string) {
    const r = await call(commands.filesQuickLook(pid, path));
    if (!r.ok) fail(t("folder.failedQuickLook"), r.error.message);
  }

  async function reveal(path: string | null) {
    const r = await call(commands.filesReveal(pid, path));
    if (!r.ok) fail(t("folder.failedReveal"), r.error.message);
  }

  function startNew(isDir: boolean, from: string | null) {
    const dir = targetDir(nodes(), from);
    const siblings = dir ? (findNode(nodes(), dir)?.children ?? []) : nodes();
    if (dir) setOpen(dir, true);
    setEditing({ kind: "new", dir, isDir, name: untitledName(siblings, isDir) });
  }

  /** Commit an inline edit. Returns false to keep the field open (error after ↩). */
  async function commitEdit(value: string, viaEnter: boolean): Promise<boolean> {
    const e = editing();
    if (!e) return true;
    const name = value.trim();
    const done = () => {
      setEditing(null);
      treeEl.focus({ preventScroll: true });
      return true;
    };
    if (e.kind === "rename" && name === baseName(e.path)) return done();
    const invalid = validateName(name);
    if (invalid) {
      if (viaEnter) {
        fail(e.kind === "rename" ? t("folder.failedRename") : t("folder.failedCreate"), invalid);
        return false;
      }
      return done();
    }
    if (e.kind === "rename") {
      const from = e.path;
      const r = await call(commands.filesRename(pid, from, joinPath(parentOf(from), name)));
      if (!r.ok) {
        fail(t("folder.failedRenameNamed", { name: baseName(from) }), r.error.message);
        return viaEnter ? false : done();
      }
      // Keep expansion of a renamed folder and its subfolders.
      const exp = expanded();
      if ([...exp].some((p) => p === from || p.startsWith(`${from}/`))) {
        setExpanded(new Set([...exp].map((p) => (p === from ? r.data : p.startsWith(`${from}/`) ? r.data + p.slice(from.length) : p))));
      }
      done();
      select(r.data, true);
      await load();
      return true;
    }
    const path = joinPath(e.dir, name);
    const r = await call(commands.filesCreate(pid, path, e.isDir));
    if (!r.ok) {
      fail(e.isDir ? t("folder.failedCreateFolder") : t("folder.failedCreateFile"), r.error.message);
      return viaEnter ? false : done();
    }
    done();
    await load();
    select(r.data, true);
    return true;
  }

  async function doTrash() {
    const path = trash();
    if (!path || trashing()) return;
    setTrashing(true);
    const rows = visible();
    const i = rows.findIndex((r) => r.node.path === path);
    const r = await call(commands.filesTrash(pid, path));
    setTrashing(false);
    setTrash(null);
    if (!r.ok) {
      fail(t("folder.failedTrash", { name: baseName(path) }), r.error.message);
      return;
    }
    // Select the next row (or the previous one at the end), outside the trashed item.
    const rest = rows.filter((x) => x.node.path !== path && !x.node.path.startsWith(`${path}/`));
    const next = rest[Math.min(Math.max(i, 0), rest.length - 1)]?.node.path ?? null;
    select(next);
    treeEl.focus({ preventScroll: true });
    await load();
  }

  // ── Context menu ─────────────────────────────────────────────────────────
  function openMenu(target: string | null, at?: { x: number; y: number }) {
    let point = at;
    if (!point) {
      const r = target ? rowEls.get(target)?.getBoundingClientRect() : treeEl.getBoundingClientRect();
      point = r ? { x: r.left + 8, y: target ? r.bottom : r.top } : { x: 0, y: 0 };
    }
    setSelected(target);
    const m = { target, at: { x: point.x, y: point.y, width: 0, height: 0 } };
    setMenuShown(m);
    setMenu(m);
  }

  const menuItems = (target: string | null): MenuEntry[] => {
    const create: MenuEntry[] = [
      { id: "new-file", label: t("folder.newFile") },
      { id: "new-folder", label: t("folder.newFolder") },
    ];
    if (!target) return [...create, { kind: "separator" }, { id: "reveal", label: t("folder.reveal") }];
    return [
      { id: "open", label: t("folder.open"), shortcut: KEY_LABELS.enter },
      { kind: "separator" },
      ...create,
      { id: "rename", label: t("folder.rename") },
      { id: "reveal", label: t("folder.reveal") },
      { kind: "separator" },
      { id: "trash", label: t("folder.moveToTrash"), shortcut: KEY_LABELS.trash },
    ];
  };

  function runMenu(id: string, target: string | null) {
    setMenu(null);
    if (id === "open" && target) open(target);
    else if (id === "new-file") startNew(false, target);
    else if (id === "new-folder") startNew(true, target);
    else if (id === "rename" && target) setEditing({ kind: "rename", path: target });
    else if (id === "reveal") void reveal(target);
    else if (id === "trash" && target) setTrash(target);
    if (id !== "new-file" && id !== "new-folder" && id !== "rename" && id !== "trash") treeEl.focus({ preventScroll: true });
  }

  // ── Keyboard ─────────────────────────────────────────────────────────────
  function onKeyDown(e: KeyboardEvent) {
    if (editing() || e.defaultPrevented) return;
    const sel = selected();
    if ((e.key === "Delete" || (isMac && e.key === "Backspace")) && !e.altKey && !e.shiftKey) {
      if (sel) {
        e.preventDefault();
        setTrash(sel);
      }
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (TREE_KEYS.has(e.key)) {
      e.preventDefault();
      const m = treeKey(visible(), expanded(), sel, e.key as TreeKey);
      if (m.expand) setOpen(m.expand, true);
      if (m.collapse) setOpen(m.collapse, false);
      if (m.select) select(m.select, true);
    } else if (e.key === "Enter" && sel) {
      e.preventDefault();
      open(sel);
    } else if (e.key === " " && sel && isMac) {
      e.preventDefault();
      void quickLook(sel);
    }
  }

  // ── Finder drops ─────────────────────────────────────────────────────────
  onMount(() => {
    let paths: string[] = [];
    const hit = (x: number, y: number): { inside: boolean; row: string | null } => {
      const el = document.elementFromPoint?.(x, y);
      if (!el || !paneEl.contains(el)) return { inside: false, row: null };
      return { inside: true, row: (el.closest("[data-path]") as HTMLElement | null)?.dataset.path ?? null };
    };
    const target = (row: string | null) => {
      const dir = dropDir(nodes(), row);
      return findNode(nodes(), dir)?.is_dir ? dir : "";
    };
    onCleanup(
      subscribeFileDrops((e) => {
        if (e.type === "leave") {
          paths = [];
          setDropTarget(null);
          return;
        }
        if (e.type === "enter") paths = e.paths.filter(isImportable);
        if (!paths.length) return;
        const h = hit(e.x, e.y);
        if (!h.inside) {
          setDropTarget(null);
          return;
        }
        if (e.type !== "drop") {
          setDropTarget(target(h.row));
          return;
        }
        const dir = dropDir(nodes(), h.row);
        const sources = e.paths.filter(isImportable);
        setDropTarget(null);
        paths = [];
        void importFiles(sources, dir, e.paths.length - sources.length);
      }),
    );
  });

  async function importFiles(sources: string[], dir: string, skipped: number) {
    if (!sources.length) return;
    const r = await call(commands.filesImport(pid, sources, dir));
    if (!r.ok) {
      fail(t("folder.failedImport", { dir }), r.error.message);
      return;
    }
    if (dir) setOpen(dir, true);
    await load();
    if (r.data[0]) select(r.data[0], true);
    const n = r.data.length;
    toast.show({
      title: n === 1 ? t("folder.addedOne", { name: baseName(r.data[0]!), dir }) : t("folder.addedMany", { count: n, dir }),
      meta: skipped ? tn("folder.skipped", skipped) : undefined,
      tone: "success",
    });
  }

  // ── Header ───────────────────────────────────────────────────────────────
  const [home] = createResource(async () => {
    if (!inTauri) return null;
    try {
      const { homeDir } = await import("@tauri-apps/api/path");
      return await homeDir();
    } catch {
      return null;
    }
  });
  const rootLabel = () => {
    const root = writeSession(pid).info()?.root;
    return root ? tildify(root, home() ?? null) : "";
  };

  // ── API for deep links / tests ───────────────────────────────────────────
  setFolderApi({
    projectId: pid,
    ready: loaded,
    select: (p) => select(p, true),
    openMenu,
    row: (p) => rowEls.get(p),
  });
  onCleanup(() => setFolderApi(null));

  // ── Rendering ────────────────────────────────────────────────────────────
  const rowId = (path: string) => `${base}-${encodeURIComponent(path)}`;

  function NameField(p: { initial: string; isDir: boolean }) {
    let input!: HTMLInputElement;
    let settled = false;
    onMount(() => {
      input.focus({ preventScroll: true });
      const [a, b] = stemRange(p.initial, p.isDir);
      input.setSelectionRange(a, b);
    });
    const commit = async (viaEnter: boolean) => {
      if (settled) return;
      settled = true;
      const ok = await commitEdit(input.value, viaEnter);
      if (!ok) {
        settled = false;
        input.focus();
      }
    };
    const stop = (e: Event) => e.stopPropagation();
    return (
      <input
        ref={input}
        class={s.nameInput}
        value={p.initial}
        spellcheck={false}
        autocomplete="off"
        aria-label={t("folder.name")}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") {
            e.preventDefault();
            void commit(true);
          } else if (e.key === "Escape") {
            e.preventDefault();
            settled = true;
            setEditing(null);
            treeEl.focus({ preventScroll: true });
          }
        }}
        onBlur={() => void commit(false)}
        onPointerDown={stop}
        onClick={stop}
        onDblClick={stop}
        onContextMenu={stop}
      />
    );
  }

  /** Children of an expanded folder: height + opacity with `spring.default` when the user toggles it. */
  function Group(p: { path: string; open: boolean; children: JSX.Element }) {
    const settle = (el: HTMLElement) => {
      el.style.height = "";
      el.style.overflow = "";
    };
    const presence = createPresence(() => p.open, {
      enter: (el) => {
        if (lastToggled !== p.path) {
          el.style.opacity = "";
          return;
        }
        el.style.overflow = "hidden";
        const c = move(el, { height: [0, el.scrollHeight], opacity: [0, 1] } as never, "default");
        void c.finished.then(() => settle(el));
        return c;
      },
      exit: (el) => {
        if (lastToggled !== p.path) return;
        el.style.overflow = "hidden";
        return move(el, { height: [el.offsetHeight, 0], opacity: 0 } as never, "default");
      },
      reenter: (el) => {
        const c = move(el, { height: el.scrollHeight, opacity: 1 } as never, "default");
        void c.finished.then(() => settle(el));
        return c;
      },
    });
    return (
      <Show when={presence.mounted()}>
        <div ref={presence.ref} role="group" class={s.group}>
          {p.children}
        </div>
      </Show>
    );
  }

  function NewRow(p: { depth: number; isDir: boolean; name: string }) {
    return (
      <div role="treeitem" aria-level={p.depth + 1} aria-selected="true" class={s.item}>
        <div class={cx(s.row, s.selected)} style={{ "--depth": p.depth }}>
          <span class={s.disclosure} />
          <span class={s.icon}>
            <FileKindIcon kind={p.isDir ? "folder" : "typ"} />
          </span>
          <NameField initial={p.name} isDir={p.isDir} />
        </div>
      </div>
    );
  }

  const newIn = (dir: string) => {
    const e = editing();
    return e?.kind === "new" && e.dir === dir ? e : null;
  };

  function Children(p: { list: readonly FileNode[]; depth: number; dir: string }) {
    return (
      <>
        <Show when={newIn(p.dir)}>{(e) => <NewRow depth={p.depth} isDir={e().isDir} name={e().name} />}</Show>
        <Show when={!!p.dir && p.list.length === 0 && !newIn(p.dir)}>
          <div class={s.emptyFolder} style={{ "--depth": p.depth }}>
            <span class={s.emptyFolderIcon}>
              <ExportSmall />
            </span>
            <span class={s.emptyFolderTitle}>{t("states.write.folderEmptyTitle")}</span>
            <span class={s.emptyFolderBody}>{t("states.write.folderEmptyBody")}</span>
          </div>
        </Show>
        <For each={p.list}>{(node) => <Item node={node} depth={p.depth} />}</For>
      </>
    );
  }

  function Item(p: { node: FileNode; depth: number }) {
    const path = () => p.node.path;
    const isOpen = () => p.node.is_dir && expanded().has(p.node.path);
    const renaming = () => {
      const e = editing();
      return e?.kind === "rename" && e.path === p.node.path;
    };
    let chevron: HTMLSpanElement | undefined;
    onMount(() => {
      if (chevron) setInstant(chevron, { rotate: isOpen() ? 90 : 0 });
    });
    createEffect(
      on(
        isOpen,
        (o) => {
          if (chevron) move(chevron, { rotate: o ? 90 : 0 }, "default");
        },
        { defer: true },
      ),
    );
    return (
      <div class={s.item}>
        <div
          ref={(el) => {
            rowEls.set(p.node.path, el);
            onCleanup(() => {
              if (rowEls.get(p.node.path) === el) rowEls.delete(p.node.path);
            });
          }}
          role="treeitem"
          id={rowId(p.node.path)}
          aria-level={p.depth + 1}
          aria-expanded={p.node.is_dir ? isOpen() : undefined}
          aria-selected={selected() === p.node.path}
          aria-current={openPath() === p.node.path ? "page" : undefined}
          aria-label={p.node.detail ? `${p.node.name} ${p.node.detail}` : p.node.name}
          data-path={p.node.path}
          class={cx(
            s.row,
            openPath() === p.node.path && s.open,
            selected() === p.node.path && s.selected,
            dropTarget() === p.node.path && s.dropTarget,
          )}
          style={{ "--depth": p.depth }}
          onPointerDown={(e) => {
            // Primary or secondary button (jsdom's synthetic events carry no `button`).
            if (!(e.button > 0) || e.button === 2) setSelected(path());
          }}
          onDblClick={() => open(path())}
          onContextMenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            openMenu(path(), { x: e.clientX, y: e.clientY });
          }}
        >
          <span class={s.disclosure}>
            <Show when={p.node.is_dir}>
              <span
                ref={chevron}
                class={s.chevron}
                onPointerDown={(e) => {
                  if (e.button > 0) return;
                  e.stopPropagation();
                  setSelected(path());
                  toggle(path());
                }}
                onDblClick={(e) => e.stopPropagation()}
              >
                <Disclosure />
              </span>
            </Show>
          </span>
          <span class={s.icon}>
            <FileKindIcon kind={p.node.kind} />
          </span>
          <Show when={renaming()} fallback={<span class={s.name}>{p.node.name}</span>}>
            <NameField initial={p.node.name} isDir={p.node.is_dir} />
          </Show>
          <Show when={p.node.detail && !renaming()}>
            {" "}
            <span class={s.detail} aria-hidden="true">{p.node.detail}</span>
          </Show>
        </div>
        <Show when={p.node.is_dir}>
          <Group path={p.node.path} open={isOpen()}>
            <Children list={p.node.children} depth={p.depth + 1} dir={p.node.path} />
          </Group>
        </Show>
      </div>
    );
  }

  const trashNode = () => {
    const t = trashShown();
    return t ? findNode(nodes(), t) : null;
  };
  const trashBody = () => {
    const n = trashNode();
    if (!n) return "";
    if (n.is_dir) {
      const count = n.children.length;
      return count ? tn("folder.trashFolderItems", count) : t("folder.trashEmptyFolder");
    }
    if (n.kind === "typ" && n.detail && n.path !== "template.typ") return "The chapter is also removed from the outline and main.typ.";
    return t("folder.trashRestore");
  };

  return (
    <div ref={paneEl} class={cx(s.pane, dropTarget() === "" && s.paneDrop)}>
      <header class={s.header}>
        <span class={s.title}>{t("folder.title")}</span>
        <span class={s.path} title={writeSession(pid).info()?.root ?? undefined}>
          {rootLabel()}
        </span>
        <IconButton class={s.reveal} label={t("folder.reveal")} icon={<RevealInFinder />} onClick={() => void reveal(null)} />
      </header>
      <div
        ref={treeEl}
        role="tree"
        aria-label={t("folder.treeLabel")}
        tabIndex={0}
        aria-activedescendant={selected() && rowEls.has(selected()!) ? rowId(selected()!) : undefined}
        class={s.tree}
        onKeyDown={onKeyDown}
        onPointerDown={(e) => {
          if (!(e.target as HTMLElement).closest("[data-path]") && !editing()) setSelected(null);
        }}
        onContextMenu={(e) => {
          e.preventDefault();
          openMenu(null, { x: e.clientX, y: e.clientY });
        }}
      >
        <Show when={failed()}>
          <p class={s.message}>{failed()}</p>
        </Show>
        <Children list={state.nodes} depth={0} dir="" />
      </div>
      <footer class={s.hint}>{t("folder.hint")}</footer>

      <Popover
        open={!!menu()}
        onClose={() => {
          setMenu(null);
          if (!editing() && !trash()) treeEl.focus({ preventScroll: true });
        }}
        anchor={() => menu()?.at}
        placement="bottom-start"
        offset={0}
        width={220}
        role="menu"
        label={t("folder.actions")}
      >
        <Show when={menuShown()}>
          {(m) => (
            <Menu
              class={s.contextMenu}
              items={menuItems(m().target)}
              label={m().target ? t("folder.actionsFor", { name: baseName(m().target!) }) : t("folder.folderActions")}
              onSelect={(id) => runMenu(id, m().target)}
              onClose={() => setMenu(null)}
            />
          )}
        </Show>
      </Popover>

      <Popover
        open={!!trash()}
        onClose={() => {
          setTrash(null);
          treeEl.focus({ preventScroll: true });
        }}
        anchor={() => {
          const t = trashShown();
          return t ? rowEls.get(t) : null;
        }}
        placement="bottom-start"
        offset={4}
        width={280}
        label={t("folder.moveToTrash")}
      >
        <div class={s.confirm}>
          <div class={s.confirmTitle}>{t("folder.trashTitle", { name: trashNode()?.name ?? "" })}</div>
          <p class={s.confirmBody}>{trashBody()}</p>
          <div class={s.confirmActions}>
            <Button variant="secondary" size={30} onClick={() => setTrash(null)}>
              {t("write.prompt.cancel")}
            </Button>
            <Button variant="primary" tone="danger" size={30} loading={trashing()} onClick={() => void doTrash()} data-autofocus>
              {t("folder.moveToTrash")}
            </Button>
          </div>
        </div>
      </Popover>
    </div>
  );
}
