/**
 * 05D Sync conflict — Review. One paragraph pair at a time; click a side to
 * choose it, or "Keep both" to append the other version as a comment. Nothing
 * on disk is overwritten until a choice is made.
 */
import { createEffect, createSignal, For, Show } from "solid-js";
import { Button, EmptyState, Sheet, Spinner, toast } from "~/components";
import { cx } from "~/components/lib/overlay";
import type { ConflictDetail, ConflictHunk, SyncConflicts } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { now } from "~/shell/stores";
import { t } from "~/i18n";
import { conflictSheetTitle, resolveToastTitle, shortWhen } from "./model";
import { closeConflictReview, conflictReviewProject, loadConflictDetail, loadConflicts, resolveConflict } from "./store";
import s from "./ConflictSheet.module.css";

type Choice = "keep-mine" | "keep-theirs" | "keep-both";
type Side = "mine" | "theirs";

/** Always mounted (`registerOverlay("sync-conflict")`). */
export function ConflictSheetHost() {
  return (
    <Sheet
      open={!!conflictReviewProject()}
      onClose={closeConflictReview}
      width={740}
      top="150px"
      labelledBy="conflict-sheet-title"
      class={s.sheet}
    >
      <Show when={conflictReviewProject()} keyed>
        {(id) => <ConflictBody projectId={id} />}
      </Show>
    </Sheet>
  );
}

async function fetchConflicts(projectId: string): Promise<SyncConflicts | null> {
  return loadConflicts(projectId, true);
}

/** Prose for the review sheet: citations and label markup stay in the source diff, not here. */
export function prose(text: string): string {
  let out = text;
  for (;;) {
    const next = out.replace(/\s*@[A-Za-z0-9_:.-]+/g, "").replace(/\s*<[A-Za-z0-9_:.-]+>/g, "");
    if (next === out) return out;
    out = next;
  }
}
function words(spans: ConflictHunk["mine"]): Array<{ text: string; changed: boolean }> {
  return spans
    .map((w) => ({ text: prose(w.text), changed: w.changed }))
    .filter((w) => w.text.length > 0);
}

function ConflictBody(props: { projectId: string }) {
  const [data, setData] = createSignal<SyncConflicts | null>(null);
  const [loading, setLoading] = createSignal(true);
  const [selected, setSelected] = createSignal<string | null>(null);
  const [detail, setDetail] = createSignal<ConflictDetail | null>(null);
  const [detailError, setDetailError] = createSignal<string | null>(null);
  const [detailLoading, setDetailLoading] = createSignal(false);
  const [hunk, setHunk] = createSignal(0);
  const [side, setSide] = createSignal<Side>("mine");
  const [keepBoth, setKeepBoth] = createSignal(false);
  const [resolving, setResolving] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  createEffect(() => {
    setLoading(true);
    void fetchConflicts(props.projectId).then((c) => {
      setData(c);
      setLoading(false);
      setSelected(c?.files[0]?.path ?? null);
    });
  });
  useScreenReady(() => !loading());

  // Load the selected file's paragraphs (ignore stale responses).
  let seq = 0;
  createEffect(() => {
    const path = selected();
    setHunk(0);
    setSide("mine");
    setKeepBoth(false);
    setError(null);
    if (!path) {
      setDetail(null);
      return;
    }
    const mine = ++seq;
    setDetailLoading(true);
    setDetailError(null);
    void loadConflictDetail(props.projectId, path).then((data) => {
      if (mine !== seq) return;
      setDetailLoading(false);
      setDetail(data);
    }).catch((e: unknown) => {
      if (mine !== seq) return;
      setDetailLoading(false);
      setDetail(null);
      setDetailError(e instanceof Error ? e.message : String(e));
    });
  });

  const file = () => data()?.files.find((f) => f.path === selected()) ?? data()?.files[0] ?? null;
  const currentHunk = (): ConflictHunk | null => detail()?.hunks[hunk()] ?? detail()?.hunks[0] ?? null;

  const choice = (): Choice => {
    if (keepBoth()) return "keep-both";
    return side() === "mine" ? "keep-mine" : "keep-theirs";
  };

  const resolve = async () => {
    const f = file();
    if (!f) return;
    const picked = choice();
    setResolving(true);
    setError(null);
    const r = await resolveConflict(props.projectId, f.path, picked);
    setResolving(false);
    if (!r.ok) {
      setError(r.message);
      return;
    }
    toast.show({ title: resolveToastTitle(f, picked), tone: "success" });
    setData(r.conflicts);
    if (r.conflicts.files.length === 0) {
      toast.show({ title: t("sync.conflict.syncedTitle"), meta: t("sync.conflict.syncedMeta"), tone: "success" });
      closeConflictReview();
      return;
    }
    if (!r.conflicts.files.some((x) => x.path === selected())) setSelected(r.conflicts.files[0]!.path);
  };

  const times = () => ({
    mine: data()?.mine_at ? shortWhen(data()!.mine_at!, now()) : t("sync.conflict.thisMac"),
    theirs: data()?.theirs_at
      ? `${shortWhen(data()!.theirs_at!, now())} · ${t("sync.conflict.viaGithub")}`
      : t("sync.conflict.viaGithub"),
  });

  return (
    <div class={s.body}>
      <Show
        when={!loading()}
        fallback={
          <div class={s.centered}>
            <Spinner size={18} />
            <span>{t("sync.conflict.lookingForChanges")}</span>
          </div>
        }
      >
        <Show
          when={data() && data()!.files.length > 0}
          fallback={
            <EmptyState
              class={s.empty}
              title={t("sync.conflict.inSyncTitle")}
              message={t("sync.conflict.inSyncMessage")}
              action={
                <Button variant="secondary" onClick={closeConflictReview}>
                  {t("sync.conflict.done")}
                </Button>
              }
            />
          }
        >
          <Show when={file()}>
            {(f) => (
              <>
                <header class={s.header}>
                  <div class={s.eyebrow}>{t("sync.conflict.syncEyebrow")}</div>
                  <h2 class={s.title} id="conflict-sheet-title">
                    {conflictSheetTitle(f(), detail()?.hunks.length ?? f().hunks)}
                  </h2>
                  <p class={s.subtitle}>{t("sync.conflict.intro")}</p>
                  <Show when={data()!.files.length > 1}>
                    <div class={s.files} role="tablist" aria-label={t("sync.conflict.changedFiles")}>
                      <For each={data()!.files}>
                        {(x) => (
                          <button
                            type="button"
                            role="tab"
                            aria-selected={x.path === f().path}
                            class={cx(s.fileTab, x.path === f().path && s.fileTabOn)}
                            onClick={() => setSelected(x.path)}
                          >
                            {x.title}
                          </button>
                        )}
                      </For>
                    </div>
                  </Show>
                </header>

                <Show
                  when={!detailLoading()}
                  fallback={
                    <div class={s.centered}>
                      <Spinner size={16} />
                      <span>{t("sync.conflict.loadingChapter")}</span>
                    </div>
                  }
                >
                  <Show when={currentHunk()} fallback={<p class={s.error}>{detailError() ?? t("sync.conflict.changedWhileOpen")}</p>}>
                    {(h) => (
                      <>
                        <div class={s.compare}>
                          <button
                            type="button"
                            class={cx(s.card, side() === "mine" && s.selected)}
                            aria-pressed={side() === "mine"}
                            onClick={() => {
                              setSide("mine");
                              setKeepBoth(false);
                            }}
                          >
                            <span class={s.cardHead}>
                              <span class={cx(s.cardLabel, side() === "mine" && s.labelOn)}>{t("sync.conflict.onThisMac")}</span>
                              <span class={s.time}>{times().mine}</span>
                            </span>
                            <span class={s.para}>
                              <For each={words(h().mine)}>{(w) => <span class={cx(s.word, w.changed && s.changed)}>{w.text}</span>}</For>
                            </span>
                          </button>
                          <button
                            type="button"
                            class={cx(s.card, side() === "theirs" && s.selected)}
                            aria-pressed={side() === "theirs"}
                            onClick={() => {
                              setSide("theirs");
                              setKeepBoth(false);
                            }}
                          >
                            <span class={s.cardHead}>
                              <span class={cx(s.cardLabel, side() === "theirs" && s.labelOn)}>{t("sync.conflict.otherDevice")}</span>
                              <span class={s.time}>{times().theirs}</span>
                            </span>
                            <span class={s.para}>
                              <For each={words(h().theirs)}>{(w) => <span class={cx(s.word, w.changed && s.changed)}>{w.text}</span>}</For>
                            </span>
                          </button>
                        </div>

                        <div class={s.keepBothWrap}>
                          <div class={s.keepBoth}>
                            <button
                              type="button"
                              role="checkbox"
                              aria-checked={keepBoth()}
                              aria-label={t("sync.conflict.keepBothLabel")}
                              class={cx(s.checkbox, keepBoth() && s.checkboxOn)}
                              onClick={() => setKeepBoth((v) => !v)}
                            >
                              <Show when={keepBoth()}>
                                <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                                  <path d="M2 5.2l2 2L8 3.2" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                                </svg>
                              </Show>
                            </button>
                            <span class={s.keepText}>
                              {t("sync.conflict.keepBoth")}
                              <span class={s.muted}>{t("sync.conflict.keepBothHint")}</span>
                            </span>
                            <span class={s.paragraph}>
                              {t("sync.conflict.paragraphOf", { current: hunk() + 1, total: detail()!.hunks.length })}{" "}
                              <span class={s.path}>{f().path.split("/").at(-1)}</span>
                              <Show when={detail()!.hunks.length > 1}>
                                <button
                                  type="button"
                                  class={s.nextHunk}
                                  onClick={() => {
                                    setSide("mine");
                                    setKeepBoth(false);
                                    setHunk((i) => (i + 1) % detail()!.hunks.length);
                                  }}
                                >
                                  {t("sync.conflict.next")}
                                </button>
                              </Show>
                            </span>
                          </div>
                        </div>
                      </>
                    )}
                  </Show>
                </Show>

                <Show when={error()}>
                  <p class={s.error} role="alert">
                    {error()}
                  </p>
                </Show>

                <footer class={s.footer}>
                  <span class={s.hint}>{t("sync.conflict.clickSide")}</span>
                  <Button variant="secondary" onClick={closeConflictReview}>
                    {t("sync.conflict.later")}
                  </Button>
                  <Button loading={resolving()} disabled={!file()} onClick={() => void resolve()}>
                    {keepBoth()
                      ? t("sync.conflict.keepBothButton")
                      : side() === "mine"
                        ? t("sync.conflict.keepMineButton")
                        : t("sync.conflict.keepTheirsButton")}
                  </Button>
                </footer>
              </>
            )}
          </Show>
        </Show>
      </Show>
    </div>
  );
}

/** Small helper for tests / deep links: opening the review resolves conflicts first. */
export { fetchConflicts };
