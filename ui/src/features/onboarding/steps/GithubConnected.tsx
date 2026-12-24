import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { Avatar, MenuPopover, SegmentedControl, TextField, Toggle, type MenuEntry } from "~/components";
import { Info, Lock } from "~/design/icons";
import { call, commands, type PendingRepo, type RepoInfo } from "~/ipc/client";
import { flow, signIn } from "../deviceFlow";
import { createNameCheck, nameMessage } from "../nameCheck";
import { cancelWaitForAccess, openGithub, wait, waitForAccess } from "../repoAccess";
import type { StepProps } from "../steps";
import { StepLayout, type PrimaryAction } from "../StepLayout";
import {
  fixtureFocus,
  isFixture,
  onboarding,
  saveOnboarding,
  setOnboarding,
  type BrowserSetup,
} from "../state";
import { nextBrowserStep, RepoAccessPanel } from "./RepoAccessPanel";
import { t } from "~/i18n";
import { KeyringQuietLine, sessionOnly, showKeyringQuietLine } from "~/features/sync/KeyringNotice";
import s from "./GithubConnected.module.css";
import ui from "./shared.module.css";

const ACCESS_ID = "__give-access";
const REFRESH_ID = "__refresh";

type Visibility = "private" | "public";

function pendingFrom(r: RepoInfo): PendingRepo {
  return {
    owner: r.owner,
    name: r.name,
    private: r.private,
    clone_url: r.clone_url,
    auto_backup: onboarding.repo.autoBackup,
  };
}

/**
 * 11F Connected to GitHub: name + visibility, create the repo now (or pick an
 * existing one). Paper Writer is a GitHub App with access to selected
 * repositories only: when it can't create the repository itself
 * (`needs-browser`), 11F shows two browser steps and continues by itself once
 * the repository is accessible.
 */
export function GithubConnected(props: StepProps) {
  let nameInput: HTMLInputElement | undefined;
  let existingLink: HTMLButtonElement | undefined;
  const [creating, setCreating] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [pickerOpen, setPickerOpen] = createSignal(false);
  const [repos, setRepos] = createSignal<RepoInfo[] | null>(null);
  const [accessUrl, setAccessUrl] = createSignal<string | null>(null);
  const [reposError, setReposError] = createSignal<string | null>(null);

  const login = () => onboarding.account?.login ?? "you";
  const displayName = () => onboarding.account?.name ?? onboarding.profile.name ?? login();
  const check = createNameCheck(
    () => onboarding.repo.name,
    () => !isFixture() && !!onboarding.account,
  );
  const fieldError = () => error() ?? nameMessage(check());

  const finish = (repo: PendingRepo) => {
    setOnboarding("pendingRepo", repo);
    void saveOnboarding({ pending_repo: repo, backup_choice: "github" });
    props.next();
  };

  // ── Browser steps (needs-browser) ──────────────────────────────────────────
  const awaitAccess = async (setup: BrowserSetup) => {
    const repo = await waitForAccess(setup.name);
    if (repo && onboarding.browser?.name === setup.name) {
      setOnboarding("browser", null);
      finish(pendingFrom(repo));
    }
  };

  const leaveBrowserSteps = () => {
    cancelWaitForAccess();
    setOnboarding("browser", null);
    setOnboarding("browserOpened", { create: false, access: false });
  };

  /** Open a browser step on github.com and mark it as opened (moves the highlight on). */
  const openStep = async (step: "create" | "access") => {
    const b = onboarding.browser;
    if (!b) return;
    setOnboarding("browserOpened", step, true);
    if (isFixture()) return;
    setError(await openGithub(step === "create" ? b.new_repo_url : b.access_url));
    // Restart the wait if it timed out meanwhile, so finishing on GitHub continues by itself.
    if (wait().phase !== "waiting") void awaitAccess(b);
  };

  onMount(() => {
    if (isFixture()) return;
    // Back on 11F with the browser steps still open (e.g. Back, then Continue): resume waiting.
    if (onboarding.browser) void awaitAccess(onboarding.browser);
    else nameInput?.focus({ preventScroll: true });
  });
  onCleanup(() => {
    if (!isFixture()) cancelWaitForAccess();
  });

  const create = async () => {
    setError(null);
    const st = check();
    if (st.status === "taken" || st.status === "invalid") return;
    setCreating(true);
    const r = await call(commands.githubCreateRepo(onboarding.repo.name, onboarding.repo.isPrivate));
    setCreating(false);
    if (r.ok && r.data.status === "ready") return finish(pendingFrom(r.data.repo));
    if (r.ok && r.data.status === "needs-browser") {
      const setup = r.data;
      setOnboarding("browser", setup);
      setOnboarding("browserOpened", { create: false, access: false });
      void awaitAccess(setup);
      // The user just asked to create the repository: continue right away on GitHub.
      const first = nextBrowserStep(setup, onboarding.browserOpened);
      if (first) void openStep(first);
      return;
    }
    if (r.ok) return;
    if (r.error.kind === "Conflict") setError("Name already taken");
    else if (r.error.kind === "Auth") setError("Your GitHub sign-in expired. Use “Switch account” to reconnect.");
    else if (r.error.kind === "Network") setError("Couldn’t reach GitHub. Check your connection and try again.");
    else setError(r.error.message);
  };

  const switchAccount = async () => {
    const account = await signIn();
    if (account) {
      leaveBrowserSteps();
      setOnboarding("account", account);
      setError(null);
      setRepos(null);
    }
  };

  // ── "Use an existing repository…" (repositories the app can access) ────────
  const loadRepos = async () => {
    setReposError(null);
    const r = await call(commands.githubListRepos());
    if (r.ok) {
      setRepos(r.data.repos);
      setAccessUrl(r.data.access_url);
    } else {
      setReposError(
        r.error.kind === "Auth"
          ? "Reconnect GitHub to see the repositories."
          : "Couldn’t load the repositories.",
      );
    }
  };

  const openPicker = async () => {
    setPickerOpen(true);
    if (repos() || isFixture()) return;
    await loadRepos();
  };

  const pickerItems = (): MenuEntry[] => {
    const list = repos();
    const footer: MenuEntry[] = [
      { kind: "separator" },
      { id: ACCESS_ID, label: "Give access to another repository…", tone: "accent" },
      { id: REFRESH_ID, label: "Refresh list" },
    ];
    if (reposError()) return [{ kind: "header", label: reposError()! }, ...footer.slice(2)];
    if (!list) return [{ kind: "header", label: "Loading repositories…" }];
    if (!list.length)
      return [{ kind: "header", label: "Paper Writer can’t access any repository yet" }, ...footer];
    return [
      ...list.map((r) => ({
        id: `${r.owner}/${r.name}`,
        label: r.name,
        subtitle: `${r.owner} · ${r.private ? "Private" : "Public"}`,
        icon: r.private ? <Lock size={11} color="var(--c-text-3)" /> : undefined,
      })),
      ...footer,
    ];
  };

  const onPick = (id: string) => {
    if (id === ACCESS_ID) {
      const url = accessUrl();
      if (url) void open(url);
      return;
    }
    if (id === REFRESH_ID) {
      setRepos(null);
      void loadRepos();
      // The menu closes on select; reopen it to show the fresh list.
      queueMicrotask(() => setPickerOpen(true));
      return;
    }
    const r = repos()?.find((x) => `${x.owner}/${x.name}` === id);
    if (r) {
      leaveBrowserSteps();
      finish(pendingFrom(r));
    }
  };

  const flowError = () => {
    const f = flow();
    return f.phase === "error" ? f.message : null;
  };

  const primary = (): PrimaryAction => {
    const b = onboarding.browser;
    if (!b)
      return {
        label: "Create repository & continue",
        loading: creating(),
        disabled: check().status === "invalid" || check().status === "taken",
        onClick: () => void create(),
      };
    // The big button is always the user's next action on GitHub.
    const next = nextBrowserStep(b, onboarding.browserOpened);
    if (next === "create") return { label: "Create repository on GitHub", onClick: () => void openStep("create") };
    if (next === "access") return { label: "Give access on GitHub", onClick: () => void openStep("access") };
    return {
      label: "Check again",
      onClick: () => {
        cancelWaitForAccess();
        void awaitAccess(b);
      },
    };
  };

  return (
    <StepLayout
      mark={40}
      title={t("shell.onboarding.github.title")}
      subtitle={
        onboarding.browser
          ? "Finish two quick steps on GitHub. Paper Writer continues by itself."
          : "Now let’s create a private home for your thesis. We’ll set it up for you."
      }
      primary={primary()}
      below={
        <>
          <Show when={flowError() ?? (onboarding.browser ? error() : null)}>
            <span class={ui.error} role="alert">
              {flowError() ?? error()}
            </span>
          </Show>
          <Show when={onboarding.browser}>
            <button type="button" class={ui.link} onClick={leaveBrowserSteps}>
              {t("shell.onboarding.github.cancel")}
            </button>
          </Show>
          <button
            ref={existingLink}
            type="button"
            class={ui.link}
            hidden={!!onboarding.browser}
            onClick={() => void openPicker()}
          >
            {t("shell.onboarding.github.useExisting")}
          </button>
          <MenuPopover
            open={pickerOpen()}
            onClose={() => setPickerOpen(false)}
            anchor={() => existingLink}
            placement="bottom"
            width={320}
            filterable
            label={t("shell.onboarding.github.repositories")}
            items={pickerItems()}
            onSelect={onPick}
          />
        </>
      }
    >
      <div class={s.column}>
        <div class={s.accountCard}>
          <div class={s.account}>
            <Avatar name={displayName()} src={onboarding.account?.avatar_url} size={36} gradient="github" badge />
            <div class={s.who}>
              <span class={s.name}>{displayName()}</span>
              <span class={s.login}>
                {sessionOnly(onboarding.account?.keychain)
                  ? `@${login()} · ${t("shell.keyring.signedInUntilQuit")}`
                  : t("shell.onboarding.github.signedIn", { login: login() })}
              </span>
            </div>
            <button type="button" class={s.switch} onClick={() => void switchAccount()}>
              {t("shell.onboarding.github.switchAccount")}
            </button>
          </div>
          <Show when={showKeyringQuietLine(onboarding.account?.keychain)}>
            <KeyringQuietLine />
          </Show>
        </div>

        <Show
          when={!onboarding.browser}
          fallback={
            <RepoAccessPanel
              setup={onboarding.browser!}
              opened={onboarding.browserOpened}
              onOpen={(step) => void openStep(step)}
            />
          }
        >
          <TextField
            label={t("shell.onboarding.github.repoName")}
            mono
            prefix={`github.com/${login()}/`}
            value={onboarding.repo.name}
            onInput={(name) => {
              setError(null);
              setOnboarding("repo", "name", name.trim());
            }}
            inputRef={(el) => (nameInput = el)}
            focused={fixtureFocus() === "repo"}
            error={fieldError()}
          />

          <div class={ui.list} style={{ width: "auto" }}>
            <div class={`${ui.listRow} ${s.option}`}>
              <div class={s.optionText}>
                <span class={s.optionTitle}>{t("shell.onboarding.github.visibility")}</span>
                <span class={s.optionSub}>{t("shell.onboarding.github.visibilitySub")}</span>
              </div>
              <SegmentedControl<Visibility>
                variant="compact"
                label={t("shell.onboarding.github.visibility")}
                style={{ width: "184px" }}
                options={[
                  { value: "private", label: t("shell.onboarding.github.privateLabel"), icon: <Lock size={11} /> },
                  { value: "public", label: t("shell.onboarding.github.publicLabel") },
                ]}
                value={onboarding.repo.isPrivate ? "private" : "public"}
                onChange={(v) => setOnboarding("repo", "isPrivate", v === "private")}
              />
            </div>
            <div class={`${ui.listRow} ${s.option}`}>
              <div class={s.optionText}>
                <span class={s.optionTitle} id="ob-auto-backup">
                  {t("shell.onboarding.github.autoBackup")}
                </span>
                <span class={s.optionSub}>{t("shell.onboarding.github.autoBackupSub")}</span>
              </div>
              <Toggle
                checked={onboarding.repo.autoBackup}
                onChange={(v) => setOnboarding("repo", "autoBackup", v)}
                labelledBy="ob-auto-backup"
              />
            </div>
          </div>

          <div class={s.info}>
            <Info size={15} color="var(--c-accent)" />
            <span>
              {t("shell.onboarding.github.creatingBefore")}{" "}
              <span class={s.mono}>
                {t("shell.onboarding.github.repoShort", { owner: login(), name: onboarding.repo.name || "…" })}
              </span>{" "}
              ({onboarding.repo.isPrivate ? t("shell.onboarding.github.private") : t("shell.onboarding.github.public")})
            </span>
          </div>
        </Show>
      </div>
    </StepLayout>
  );
}
