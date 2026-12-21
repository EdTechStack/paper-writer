/**
 * 10B "Change…": relink to an existing GitHub repository, create a new one, or
 * stop backing up to GitHub. `needs-browser` shows the two GitHub browser steps
 * (create the repository, give Paper Writer access) and waits for them.
 */
import { Channel } from "@tauri-apps/api/core";
import { createEffect, createSignal, For, Show, untrack } from "solid-js";
import { Button, Eyebrow, SearchField, Sheet, Toggle } from "~/components";
import { cx } from "~/components/lib/overlay";
import { GitHub, Lock } from "~/design/icons";
import { t } from "~/i18n";
import {
  call,
  commands,
  type ConnectTarget,
  type RepoAccessEvent,
  type RepoInfo,
  type RepoSetup,
} from "~/ipc/client";
import { projectById } from "~/shell/stores";
import { connectRepository, disconnectRepository, revealGitFolder, syncSettings } from "./store";
import s from "./ConnectSheet.module.css";

export type ConnectSheetProps = {
  projectId: string;
  open: boolean;
  onClose: () => void;
  onConnected: () => void;
  onDisconnected: () => void;
};

type BrowserSteps = {
  owner: string;
  name: string;
  newRepoUrl: string;
  accessUrl: string;
  installed: boolean;
  repoExists: boolean;
};

export function ConnectSheet(props: ConnectSheetProps) {
  return (
    <Sheet open={props.open} onClose={props.onClose} width={560} labelledBy="connect-sheet-title">
      <Show when={props.open}>
        <SheetBody {...props} />
      </Show>
    </Sheet>
  );
}

const slug = (text: string) =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60) || "my-thesis";

function SheetBody(props: ConnectSheetProps) {
  const current = () => syncSettings(props.projectId)?.repository ?? null;
  const [repos, setRepos] = createSignal<RepoInfo[]>([]);
  const [loading, setLoading] = createSignal(true);
  const [error, setError] = createSignal<string | null>(null);
  const [query, setQuery] = createSignal("");
  const [creating, setCreating] = createSignal(false);
  const [name, setName] = createSignal(untrack(() => slug(current()?.name ?? projectById(props.projectId)?.title ?? "my-thesis")));
  const [isPrivate, setIsPrivate] = createSignal(true);
  const [steps, setSteps] = createSignal<BrowserSteps | null>(null);
  const [waiting, setWaiting] = createSignal(false);

  createEffect(() => {
    if (!props.open) return;
    setLoading(true);
    setError(null);
    setSteps(null);
    void call(commands.githubListRepos()).then((r) => {
      setLoading(false);
      if (!r.ok) {
        setError(r.error.message);
        return;
      }
      setRepos(r.data.repos);
    });
  });

  const filtered = () => {
    const q = query().trim().toLowerCase();
    if (!q) return repos();
    return repos().filter((r) => `${r.owner}/${r.name}`.toLowerCase().includes(q));
  };

  const handleSetup = async (setup: RepoSetup) => {
    if (setup.status === "ready") {
      props.onConnected();
      return;
    }
    // Browser steps: remember what we were doing so "I've finished" can retry.
    setSteps({
      owner: setup.owner,
      name: setup.name,
      newRepoUrl: setup.new_repo_url,
      accessUrl: setup.access_url,
      installed: setup.installed,
      repoExists: setup.repo_exists,
    });
  };

  const useRepo = async (repo: RepoInfo) => {
    setError(null);
    const r = await connectRepository(props.projectId, { kind: "existing", url: repo.clone_url });
    if (!r.ok) {
      setError(r.message);
      return;
    }
    await handleSetup(r.setup);
  };

  const create = async () => {
    const repoName = slug(name());
    if (!repoName) {
      setError(t("sync.connect.nameRequired"));
      return;
    }
    setCreating(true);
    setError(null);
    const target: ConnectTarget = { kind: "create", name: repoName, is_private: isPrivate() };
    const r = await connectRepository(props.projectId, target);
    setCreating(false);
    if (!r.ok) {
      setError(r.message);
      return;
    }
    await handleSetup(r.setup);
  };

  const open = (url: string) => void call(commands.githubOpenUrl(url));

  const finishBrowserSteps = async () => {
    const st = steps();
    if (!st) return;
    setWaiting(true);
    setError(null);
    const channel = new Channel<RepoAccessEvent>();
    const box: { repo: RepoInfo | null } = { repo: null };
    channel.onmessage = (e) => {
      if (e.state === "ready") box.repo = e.repo;
    };
    const waited = await call(commands.githubWaitRepoAccess(st.name, channel));
    if (!waited.ok || !box.repo) {
      setWaiting(false);
      setError(waited.ok ? t("sync.connect.notVisible") : waited.error.message);
      return;
    }
    const target: ConnectTarget = { kind: "existing", url: box.repo.clone_url };
    const connected = await connectRepository(props.projectId, target);
    setWaiting(false);
    if (!connected.ok) {
      setError(connected.message);
      return;
    }
    if (connected.setup.status === "ready") props.onConnected();
    else setError(t("sync.connect.moment"));
  };

  const disconnect = async () => {
    const r = await disconnectRepository(props.projectId);
    if (!r.ok) setError(r.message ?? t("sync.connect.changeFailed"));
    else props.onDisconnected();
  };

  return (
    <div class={s.body}>
      <header class={s.header}>
        <Eyebrow>{t("sync.connect.eyebrow")}</Eyebrow>
        <h2 class={s.title} id="connect-sheet-title">
          {steps() ? t("sync.connect.finishTitle") : t("sync.connect.title")}
        </h2>
        <p class={s.subtitle}>
          {steps() ? t("sync.connect.finishSubtitle") : t("sync.connect.subtitle")}
        </p>
      </header>

      <Show when={steps()} fallback={
        <div class={s.content}>
          <Show when={current()}>
            <div class={s.current}>
              <span class={s.currentIcon}>
                <GitHub size={16} />
              </span>
              <span class={s.rowText}>
                <span class={s.rowTitle}>{current()!.display}</span>
                <span class={s.rowMeta}>{t("sync.connect.currentRepo")}</span>
              </span>
              <Button variant="link" tone="muted" onClick={() => open(current()!.html_url)}>
                {t("sync.connect.open")}
              </Button>
            </div>
          </Show>

          <div class={s.listHead}>
            <span class={s.listTitle}>{t("sync.connect.yourRepos")}</span>
            <SearchField placeholder={t("sync.connect.searchRepos")} value={query()} onInput={setQuery} />
          </div>
          <Show
            when={!loading()}
            fallback={<p class={s.muted}>{t("sync.connect.loadingRepos")}</p>}
          >
            <Show when={!error()} fallback={<p class={s.error}>{error()}</p>}>
              <div class={s.list}>
                <For each={filtered()}>
                  {(repo) => {
                    const isCurrent = () => current()?.owner === repo.owner && current()?.name === repo.name;
                    return (
                      <button
                        type="button"
                        class={cx(s.row, isCurrent() && s.rowCurrent)}
                        disabled={isCurrent()}
                        onClick={() => void useRepo(repo)}
                      >
                        <span class={s.rowText}>
                          <span class={s.rowTitle}>
                            {repo.owner}/{repo.name}
                          </span>
                          <span class={s.rowMeta}>
                            {repo.private ? t("sync.connect.private") : t("sync.connect.public")}
                            {repo.updated_at ? t("sync.connect.updated", { date: repo.updated_at.slice(0, 10) }) : ""}
                          </span>
                        </span>
                        <span class={s.rowAction}>{isCurrent() ? t("sync.connect.current") : t("sync.connect.use")}</span>
                      </button>
                    );
                  }}
                </For>
                <Show when={filtered().length === 0}>
                  <p class={s.muted}>
                    {repos().length === 0
                      ? t("sync.connect.noneWithAccess")
                      : t("sync.connect.noMatch")}
                  </p>
                </Show>
              </div>
            </Show>
            <Show when={error()}>
              <button type="button" class={s.link} onClick={() => void open("https://github.com/apps/paper-writer/installations/new")}>
                {t("sync.connect.giveAccess")}
              </button>
            </Show>
          </Show>

          <div class={s.create}>
            <span class={s.listTitle}>{t("sync.connect.createTitle")}</span>
            <div class={s.createRow}>
              <span class={s.createPrefix}>
                {t("sync.connect.githubPrefix", { owner: current()?.owner ?? t("sync.connect.you") })}
              </span>
              <input
                class={s.input}
                value={name()}
                aria-label={t("sync.connect.repositoryName")}
                spellcheck={false}
                onInput={(e) => setName(e.currentTarget.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void create();
                  }
                }}
              />
              <Button variant="secondary" loading={creating()} onClick={() => void create()}>
                {t("sync.connect.create")}
              </Button>
            </div>
            <label class={s.privateRow}>
              <Toggle size="sm" checked={isPrivate()} onChange={setIsPrivate} label={t("sync.connect.privateRepo")} />
              <span>
                <span class={s.rowTitle}>
                  {t("sync.connect.privateRepo")} <Lock size={10} />
                </span>
                <span class={s.rowMeta}>{t("sync.connect.privateRepoDetail")}</span>
              </span>
            </label>
          </div>

          <div class={s.footer}>
            <Button
              variant="secondary"
              tone={current() ? "danger" : undefined}
              onClick={() => (current() ? void disconnect() : props.onClose())}
            >
              {current() ? t("sync.connect.onlyOnMac") : t("sync.connect.cancel")}
            </Button>
            <div class={s.footerRight}>
              <Button variant="link" tone="muted" onClick={() => revealGitFolder(props.projectId)}>
                {t("sync.connect.showFolder")}
              </Button>
              <Button variant="secondary" onClick={props.onClose}>
                {t("sync.connect.close")}
              </Button>
            </div>
          </div>
        </div>
      }>
        {(st) => (
          <div class={s.content}>
            <ol class={s.steps}>
              <li class={s.step}>
                <span class={s.stepNumber}>1</span>
                <span class={s.rowText}>
                  <span class={s.rowTitle}>{t("sync.connect.stepCreate")}</span>
                  <span class={s.rowMeta}>
                    {st().repoExists
                      ? t("sync.connect.stepCreateExists")
                      : `github.com/${st().owner}/${st().name}`}
                  </span>
                </span>
                <Show when={!st().repoExists}>
                  <Button variant="secondary" onClick={() => open(st().newRepoUrl)}>
                    {t("sync.connect.openGithub")}
                  </Button>
                </Show>
              </li>
              <li class={s.step}>
                <span class={s.stepNumber}>2</span>
                <span class={s.rowText}>
                  <span class={s.rowTitle}>{t("sync.connect.stepAccess")}</span>
                  <span class={s.rowMeta}>{t("sync.connect.stepAccessDetail")}</span>
                </span>
                <Button variant="secondary" onClick={() => open(st().accessUrl)}>
                  {t("sync.connect.openGithub")}
                </Button>
              </li>
            </ol>
            <Show when={error()}>
              <p class={s.error} role="alert">
                {error()}
              </p>
            </Show>
            <div class={s.footer}>
              <Button variant="link" tone="muted" onClick={() => setSteps(null)}>
                {t("sync.connect.back")}
              </Button>
              <div class={s.footerRight}>
                <Button variant="secondary" onClick={props.onClose}>
                  {t("sync.connect.cancel")}
                </Button>
                <Button loading={waiting()} onClick={() => void finishBrowserSteps()}>
                  {t("sync.connect.finished")}
                </Button>
              </div>
            </div>
          </div>
        )}
      </Show>
    </div>
  );
}
