/**
 * 00K "Back up this project": the small sheet after a project is created with
 * "Back up to GitHub" on. Creating never waits for GitHub; this sheet creates
 * the repository and walks the two browser steps (create, give access).
 * "Later" keeps full local history.
 */
import { Channel } from "@tauri-apps/api/core";
import { createSignal, onMount, Show, untrack } from "solid-js";
import { Avatar, Button, Eyebrow, Sheet, toast } from "~/components";
import { t } from "~/i18n";
import { KeyringQuietLine, sessionOnly, showKeyringQuietLine } from "~/features/sync/KeyringNotice";
import { call, commands, inTauri, type GithubAccount, type RepoAccessEvent, type RepoSetup } from "~/ipc/client";
import { settings } from "~/shell/slots";
import { bootstrap } from "~/shell/stores";
import { useScreenReady } from "~/shell/screens";
import { connectRepository, disconnectRepository, loadSyncSettings } from "~/features/sync/store";
import s from "./BackupProjectSheet.module.css";

export type BackupProjectSeed = {
  projectId: string;
  title: string;
  repoName: string;
  /** Deep-link fixture: start on the browser steps without calling GitHub. */
  account?: GithubAccount | null;
  setup?: BrowserSetup;
  /** Deep-link fixture: both steps are not done yet (no "Open again"). */
  fresh?: boolean;
};

type BrowserSetup = Extract<RepoSetup, { status: "needs-browser" }>;

const [seed, setSeed] = createSignal<BackupProjectSeed | null>(null);
const [open, setOpen] = createSignal(false);

export function openBackupProjectSheet(next: BackupProjectSeed) {
  setSeed(next);
  setOpen(true);
}

export function closeBackupProjectSheet() {
  setOpen(false);
}

export function backupProjectSheetOpen() {
  return open();
}

export function BackupProjectSheetHost() {
  return (
    <Sheet open={open()} onClose={closeBackupProjectSheet} width={600} labelledBy="backup-project-title">
      <Show when={open() && seed()} keyed>
        {(project) => <SheetBody project={project} close={closeBackupProjectSheet} />}
      </Show>
    </Sheet>
  );
}

function SheetBody(props: { project: BackupProjectSeed; close: () => void }) {
  const account = () => props.project.account ?? bootstrap()?.github ?? null;
  const login = () => account()?.login ?? "you";
  // The seed is read once: the body remounts for every sheet open.
  const initialSetup = untrack(() => props.project.setup ?? null);
  const [setup, setSetup] = createSignal<BrowserSetup | null>(initialSetup);
  const [repoExists, setRepoExists] = createSignal(!!initialSetup && !untrack(() => props.project.fresh));
  const [busy, setBusy] = createSignal(false);
  const [waiting, setWaiting] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const finish = () => {
    void loadSyncSettings(props.project.projectId, true);
    toast.show({
      title: "Backed up to GitHub",
      meta: `github.com/${login()}/${props.project.repoName}`,
      tone: "success",
    });
    props.close();
  };

  const accept = (next: RepoSetup) => {
    if (next.status === "ready") {
      finish();
      return;
    }
    setRepoExists(next.repo_exists);
    setSetup(next);
    // The repository already exists: only the app access is missing, so watch for it.
    if (next.repo_exists || next.installed) void waitForAccess(next);
  };

  const start = async () => {
    if (initialSetup) return;
    setBusy(true);
    const r = await call(
      commands.syncConnect(props.project.projectId, {
        kind: "create",
        name: props.project.repoName,
        is_private: true,
      }),
    );
    setBusy(false);
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    accept(r.data);
  };

  const waitForAccess = async (current: BrowserSetup) => {
    if (!inTauri || waiting()) return;
    setWaiting(true);
    setError(null);
    const channel = new Channel<RepoAccessEvent>();
    const box: { repo: { clone_url: string } | null } = { repo: null };
    channel.onmessage = (e) => {
      if (e.state === "ready") box.repo = e.repo;
    };
    const waited = await call(commands.githubWaitRepoAccess(current.name, channel));
    if (!waited.ok || !box.repo) {
      setWaiting(false);
      setError(waited.ok ? "GitHub still doesn’t show the repository. Try again in a moment." : waited.error.message);
      return;
    }
    const connected = await connectRepository(props.project.projectId, { kind: "existing", url: box.repo.clone_url });
    setWaiting(false);
    if (!connected.ok) {
      setError(connected.message);
      return;
    }
    if (connected.setup.status === "ready") finish();
    else {
      setError("GitHub needs a moment. Try again.");
      accept(connected.setup);
    }
  };

  const open = (url: string) => {
    if (inTauri) void call(commands.githubOpenUrl(url));
  };

  const createRepo = () => {
    const st = setup();
    if (!st) return;
    open(st.new_repo_url);
    setRepoExists(true);
    void waitForAccess(st);
  };

  const giveAccess = () => {
    const st = setup();
    if (!st) return;
    open(st.access_url);
    void waitForAccess(st);
  };

  const primary = () => {
    if (!setup()) {
      void start();
      return;
    }
    if (!repoExists()) {
      createRepo();
      return;
    }
    giveAccess();
  };

  const later = async () => {
    // Nothing was connected: keep the full local history and let Settings set it up later.
    if (setup()) await disconnectRepository(props.project.projectId);
    props.close();
  };

  onMount(() => void start());
  useScreenReady(() => !inTauri || !!props.project.setup || setup() !== null);

  return (
    <div class={s.body} tabIndex={-1} data-autofocus>
      <header class={s.header}>
        <Eyebrow>{t("shell.backupSheet.eyebrow")}</Eyebrow>
        <h2 class={s.title} id="backup-project-title">
          {t("shell.backupSheet.title")}
        </h2>
        <p class={s.subtitle}>{t("shell.backupSheet.subtitle", { title: props.project.title })}</p>
      </header>

      <div class={s.content}>
        <Show when={account()}>
          {(gh) => (
            <div class={s.accountCard}>
              <div class={s.account}>
                <Avatar name={gh().name ?? gh().login} src={gh().avatar_url} size={36} gradient="github" badge />
                <div class={s.who}>
                  <span class={s.name}>{gh().name ?? gh().login}</span>
                  <span class={s.login}>
                    {sessionOnly(gh().keychain)
                      ? `@${gh().login} · ${t("shell.keyring.signedInUntilQuit")}`
                      : t("shell.backupSheet.signedIn", { login: gh().login })}
                  </span>
                </div>
                <button type="button" class={s.switch} onClick={() => settings.open("account")}>
                  {t("shell.backupSheet.switchAccount")}
                </button>
              </div>
              <Show when={showKeyringQuietLine(gh().keychain)}>
                <KeyringQuietLine />
              </Show>
            </div>
          )}
        </Show>

        <Show when={setup()}>
          {(st) => (
            <>
              <div class={s.steps}>
                <div class={s.step}>
                  <Show
                    when={repoExists()}
                    fallback={
                      <span class={s.stepNumber} aria-hidden="true">
                        1
                      </span>
                    }
                  >
                    <span class={s.stepDone} aria-hidden="true">
                      <svg width="12" height="12" viewBox="0 0 12 12">
                        <path
                          d="M2.6 6.2l2.2 2.2 4.6-4.8"
                          fill="none"
                          stroke="#FFFFFF"
                          stroke-width="1.7"
                          stroke-linecap="round"
                          stroke-linejoin="round"
                        />
                      </svg>
                    </span>
                  </Show>
                  <span class={s.stepText}>
                    <span class={s.stepTitle}>{t("shell.backupSheet.stepCreate")}</span>
                    <span class={s.stepMeta}>
                      {repoExists()
                        ? t("shell.backupSheet.opened")
                        : `github.com/${login()}/${st().name}`}
                    </span>
                  </span>
                  <button type="button" class={s.stepAction} onClick={createRepo}>
                    {repoExists() ? t("shell.backupSheet.openAgain") : t("shell.backupSheet.openGithub")}
                  </button>
                </div>
                <div class={`${s.step} ${repoExists() ? s.stepCurrent : ""}`}>
                  <span class={repoExists() ? s.stepNumber : s.stepNumberMuted} aria-hidden="true">
                    2
                  </span>
                  <span class={s.stepText}>
                    <span class={s.stepTitle}>{t("shell.backupSheet.stepAccess")}</span>
                    <span class={s.stepMeta}>
                      {t("shell.backupSheet.accessBefore")} <code class={s.mono}>{st().name}</code>
                      {t("shell.backupSheet.accessAfter")}
                    </span>
                  </span>
                  <button type="button" class={s.next} onClick={giveAccess}>
                    {t("shell.backupSheet.next")}
                  </button>
                </div>
              </div>
              <p class={s.status}>{t("shell.backupSheet.status")}</p>
            </>
          )}
        </Show>

        <Show when={error()}>
          {(message) => (
            <p class={s.error} role="alert">
              {message()}
            </p>
          )}
        </Show>
      </div>

      <footer class={s.footer}>
        <span class={s.laterNote}>{t("shell.backupSheet.laterNote")}</span>
        <Button variant="secondary" size={30} onClick={() => void later()}>
          {t("shell.backupSheet.later")}
        </Button>
        <Button size={30} loading={busy() || waiting()} onClick={primary}>
          {setup() && !repoExists() ? t("shell.backupSheet.createRepo") : t("shell.backupSheet.giveAccess")}
        </Button>
      </footer>
    </div>
  );
}
