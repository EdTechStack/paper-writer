/**
 * 00J Open from GitHub: pick one of the user's thesis repositories; it is
 * cloned into ~/Thesis on first open, then registered and opened. Reached from
 * the New Project menu and onboarding's "Open an existing project".
 */
import { createEffect, createSignal, For, Show } from "solid-js";
import { Button, EmptyState, Sheet, Spinner } from "~/components";
import { CheckStatus, Doc, GitHub } from "~/design/icons";
import { cx } from "~/components/lib/overlay";
import type { RemoteProject } from "~/ipc/client";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { bootstrap, now } from "~/shell/stores";
import { settings } from "~/shell/slots";
import { KIND_SENTENCE } from "~/features/projects/format";
import { githubProjects, loadGithubProjects, openRemoteProject } from "./store";
import { targetPathLabel, updatedLabel } from "./model";
import { closeOpenFromGithub, openFromGithubOpen as isOpen } from "./openFromGithubRequest";
import s from "./OpenFromGithub.module.css";

/** Always mounted (`registerOverlay("open-from-github")`). */
export function OpenFromGithubHost() {
  return (
    <Sheet open={isOpen()} onClose={closeOpenFromGithub} width={560} top="180px" labelledBy="open-from-github-title" class={s.sheet}>
      <Show when={isOpen()}>
        <Body />
      </Show>
    </Sheet>
  );
}

function Body() {
  const list = () => githubProjects();
  const account = () => bootstrap()?.github ?? null;
  const [selected, setSelected] = createSignal<string | null>(null);
  const projects = () => list().data?.projects ?? [];
  const selectedProject = () => projects().find((p) => key(p) === selected()) ?? projects()[0] ?? null;

  createEffect(() => {
    if (isOpen()) void loadGithubProjects();
  });
  createEffect(() => {
    if (!selected() && projects().length > 0) setSelected(key(projects()[0]!));
  });
  useScreenReady(() => !list().loading && list().fetched);

  const open = (p: RemoteProject) => {
    closeOpenFromGithub();
    void openRemoteProject(p);
  };

  return (
    <div class={s.body}>
      <header class={s.header}>
        <span class={s.eyebrow}>{t("sync.open.eyebrow")}</span>
        <h2 class={s.title} id="open-from-github-title">
          {t("sync.open.title")}
        </h2>
        <p class={s.subtitle}>{t("sync.open.subtitle")}</p>
      </header>

      <Show
        when={account()}
        fallback={
          <div class={s.content}>
            <EmptyState
              title={t("sync.open.connectTitle")}
              message={t("sync.open.connectMessage")}
              action={
                <Button
                  icon={<GitHub size={14} />}
                  onClick={() => {
                    closeOpenFromGithub();
                    settings.open("account");
                  }}
                >
                  {t("sync.open.openSettings")}
                </Button>
              }
            />
          </div>
        }
      >
        <div class={s.content}>
          <Show when={!list().loading} fallback={<Loading />}>
            <Show when={list().data ? null : list().error}>
              {(e) => (
                <EmptyState
                  title={t("sync.open.reachFailed")}
                  message={e().message}
                  action={
                    <Button variant="secondary" onClick={() => void loadGithubProjects(true)}>
                      {t("sync.open.tryAgain")}
                    </Button>
                  }
                />
              )}
            </Show>
            <Show when={list().data} fallback={<p class={s.muted}>{t("sync.open.noList")}</p>}>
              <Show
                when={projects().length > 0}
                fallback={
                  <EmptyState
                    title={t("sync.open.noneTitle")}
                    message={t("sync.open.noneMessage")}
                  />
                }
              >
                <div class={s.list} role="listbox" aria-label={t("sync.open.projectsLabel")}>
                  <For each={projects()}>
                    {(p) => {
                      const on = () => selectedProject() && key(selectedProject()!) === key(p);
                      const local = () => !!p.local_project;
                      return (
                        <button
                          type="button"
                          role="option"
                          aria-selected={!!on()}
                          class={cx(s.row, on() && s.rowOn, local() && s.rowLocal)}
                          onClick={() => setSelected(key(p))}
                          onDblClick={() => open(p)}
                        >
                          <Doc size={18} color={local() ? "var(--c-text-5)" : on() ? "var(--c-accent)" : "var(--c-text-3)"} />
                          <span class={s.rowText}>
                            <span class={s.rowTitle}>{p.name}</span>
                            <span class={s.rowMeta}>{meta(p)}</span>
                          </span>
                          <Show when={local()}>
                            <span class={s.local}>{t("sync.open.alreadyOnMac")}</span>
                          </Show>
                          <Show when={!local() && on()}>
                            <CheckStatus size={14} color="var(--c-accent)" />
                          </Show>
                        </button>
                      );
                    }}
                  </For>
                </div>
              </Show>
            </Show>
          </Show>
          <Show when={list().data?.stale}>
            <p class={s.muted}>{t("sync.open.lastList")}</p>
          </Show>
        </div>

        <footer class={s.footer}>
          <span class={s.saves}>
            <Show when={selectedProject()} fallback={t("sync.open.chooseProject")}>
              {(p) => (
                <Show when={p().local_project} fallback={savesTo(p().target_path)}>
                  {t("sync.open.alreadyOnMac")}
                </Show>
              )}
            </Show>
          </span>
          <Button variant="secondary" onClick={closeOpenFromGithub}>
            {t("sync.open.cancel")}
          </Button>
          <Button
            disabled={!selectedProject()}
            onClick={() => selectedProject() && open(selectedProject()!)}
          >
            {t("sync.open.open")}
          </Button>
        </footer>
      </Show>
    </div>
  );
}

const key = (p: RemoteProject) => `${p.owner}/${p.name}`;

function savesTo(path: string) {
  const label = targetPathLabel(path);
  const at = label.indexOf("~/Thesis/");
  return (
    <>
      {t("sync.open.savesTo")}{" "}
      <span class={s.path}>{at >= 0 ? label.slice(at) : label}</span>
    </>
  );
}

function meta(p: RemoteProject): string {
  const kind = p.kind ? KIND_SENTENCE[p.kind] : t("sync.open.thesisProject");
  const parts = [kind];
  if (p.updated_at) parts.push(t("sync.open.updated", { ago: updatedLabel(p.updated_at, now()) }));
  parts.push(p.private ? t("sync.open.private") : t("sync.open.public"));
  return parts.join(" · ");
}

function Loading() {
  return (
    <div class={s.loading}>
      <Spinner size={18} />
      <span>{t("sync.open.looking")}</span>
    </div>
  );
}
