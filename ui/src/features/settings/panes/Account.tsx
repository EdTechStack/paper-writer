/**
 * Settings › Account (Issue 1 §7.5): profile fields, GitHub account (switch /
 * sign out / connect via device flow), downloaded components with sizes and
 * versions (Remove / Update / Retry) and "Free up space". Failures are inline
 * rows ("Couldn't download · Retry", overview §1.3) — never modals.
 */
import { Channel } from "@tauri-apps/api/core";
import {
  createResource,
  createSignal,
  For,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
  untrack,
} from "solid-js";
import { Button, ProgressBar, SegmentedControl, Select, Spinner } from "~/components";
import {
  call,
  commands,
  events,
  inTauri,
  type ComponentState,
  type ComponentStatus,
  type Degree,
  type DeviceFlowEvent,
  type GithubAccount,
  type InstallProgress,
  type Profile,
  type WritingLanguage,
} from "~/ipc/client";
import { openKeychainSheet } from "~/features/sync/KeychainSheet";
import { KeyringCard, sessionOnly } from "~/features/sync/KeyringNotice";
import { useScreenReady } from "~/shell/screens";
import { projects } from "~/shell/stores";
import { isLinux } from "~/lib/platform";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, profileDoc, updateProfile } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";

// ── Formatting ───────────────────────────────────────────────────────────────
export function formatBytes(n: number): string {
  if (n >= 1 << 30) return `${(n / (1 << 30)).toFixed(1)} GB`;
  if (n >= 1 << 20) return `${Math.round(n / (1 << 20))} MB`;
  if (n >= 1 << 10) return `${Math.round(n / (1 << 10))} KB`;
  return `${n} B`;
}

/** "18 of 28 MB" (11D style). */
export function formatProgress(bytes: number, total: number): string {
  const mb = (v: number) => Math.round(v / (1 << 20));
  return total >= 1 << 20
    ? `${mb(bytes)} of ${mb(total)} MB`
    : `${formatBytes(bytes)} of ${formatBytes(total)}`;
}

/** "0.15.1" stays as is; bare data versions ("1") read as "v1". */
export function formatVersion(v: string): string {
  return /^\d+$/.test(v) ? `v${v}` : v;
}

// ── Profile ──────────────────────────────────────────────────────────────────
type TextKey = "name" | "university" | "field" | "email";

function ProfileField(props: {
  key: TextKey;
  title: string;
  subtitle?: string;
  placeholder: string;
  type?: string;
}) {
  const [error, setError] = createSignal<string | null>(null);
  const current = () => profileDoc()[props.key] ?? "";
  let input!: HTMLInputElement;

  const commit = () => {
    const v = input.value.trim();
    if (v === current()) return;
    setError(null);
    const key = props.key;
    void updateProfile(
      (p: Profile) => ({ ...p, [key]: v || null }),
      (e) => {
        setError(errorText(e));
        input.value = untrack(current);
      },
    );
  };

  return (
    <SRow
      title={props.title}
      subtitle={props.subtitle}
      error={error()}
      control={
        <input
          ref={input}
          class={s.field}
          type={props.type ?? "text"}
          aria-label={props.title}
          placeholder={props.placeholder}
          value={current()}
          spellcheck={false}
          autocomplete="off"
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") input.blur();
            else if (e.key === "Escape" && input.value !== current()) {
              e.stopPropagation();
              input.value = current();
            }
          }}
        />
      }
    />
  );
}

function ProfileSection() {
  const [degreeError, setDegreeError] = createSignal<string | null>(null);
  const [langError, setLangError] = createSignal<string | null>(null);
  return (
    <SSection title={t("shell.settings.account.profile")}>
      <ProfileField
        key="name"
        title={t("shell.settings.account.name")}
        subtitle="Used on title pages and in version history."
        placeholder={t("shell.settings.account.namePlaceholder")}
      />
      <ProfileField key="university" title={t("shell.settings.account.university")} placeholder={t("shell.settings.account.universityPlaceholder")} />
      <ProfileField key="field" title={t("shell.settings.account.field")} placeholder={t("shell.settings.account.fieldPlaceholder")} />
      <SRow
        title={t("shell.settings.account.degree")}
        keywords="bachelor master phd"
        error={degreeError()}
        control={
          <SegmentedControl<Degree | "">
            variant="settings"
            label={t("shell.settings.account.degree")}
            value={profileDoc().degree ?? ""}
            onChange={(v) => {
              setDegreeError(null);
              void updateProfile(
                (p) => ({ ...p, degree: (v || null) as Degree | null }),
                (e) => setDegreeError(errorText(e)),
              );
            }}
            options={[
              { value: "bachelor", label: "Bachelor" },
              { value: "master", label: "Master" },
              { value: "phd", label: "PhD" },
              { value: "other", label: "Other" },
            ]}
          />
        }
      />
      <SRow
        title={t("shell.settings.account.language")}
        subtitle="Default language for new projects and spell check."
        keywords="english german deutsch"
        error={langError()}
        control={
          <Select<WritingLanguage>
            label={t("shell.settings.account.language")}
            value={profileDoc().writing_language ?? "english"}
            onChange={(v) => {
              setLangError(null);
              void updateProfile(
                (p) => ({ ...p, writing_language: v }),
                (e) => setLangError(errorText(e)),
              );
            }}
            options={[
              { value: "english", label: "English" },
              { value: "german", label: "German" },
              { value: "both", label: "English + German" },
            ]}
          />
        }
      />
      <ProfileField
        key="email"
        type="email"
        title={t("shell.settings.account.email")}
        subtitle="Optional. Only sent to Unpaywall to find open-access PDFs."
        placeholder={t("shell.settings.account.emailPlaceholder")}
      />
    </SSection>
  );
}

// ── GitHub ───────────────────────────────────────────────────────────────────
type Flow =
  | { state: "idle" }
  | { state: "starting" }
  | { state: "code"; code: string; copied: boolean }
  | { state: "failed"; message: string };

function flowMessage(e: DeviceFlowEvent): string | null {
  switch (e.state) {
    case "expired":
      return "The code expired before you confirmed it.";
    case "denied":
      return "Access was denied on github.com.";
    case "failed":
      return e.message;
    default:
      return null;
  }
}

function GithubSection() {
  const [account, { mutate, refetch }] = createResource(async () => {
    const r = await call(commands.githubAccount());
    return r.ok ? r.data : null;
  });
  useScreenReady(() => !account.loading);
  const [flow, setFlow] = createSignal<Flow>({ state: "idle" });
  const [error, setError] = createSignal<string | null>(null);

  const signIn = async () => {
    setError(null);
    setFlow({ state: "starting" });
    const channel = new Channel<DeviceFlowEvent>();
    channel.onmessage = (e) => {
      if (e.state === "code") setFlow({ state: "code", code: e.code.user_code, copied: e.copied });
      const msg = flowMessage(e);
      if (msg) setFlow({ state: "failed", message: msg });
    };
    const r = await call(commands.githubSignIn(channel));
    if (r.ok) {
      mutate(r.data);
      setFlow({ state: "idle" });
    } else if (r.error.kind === "Cancelled") {
      setFlow({ state: "idle" });
    } else if (flow().state !== "failed") {
      setFlow({ state: "failed", message: r.error.message });
    }
  };

  const cancel = () => {
    void call(commands.githubCancelSignIn());
    setFlow({ state: "idle" });
  };

  const signOut = async () => {
    setError(null);
    const prev = account() ?? null;
    mutate(null);
    const r = await call(commands.githubSignOut());
    if (!r.ok) {
      mutate(prev);
      setError(errorText(r.error));
    }
  };

  const [retrying, setRetrying] = createSignal(false);
  const busy = () => flow().state === "starting" || flow().state === "code";
  const keychainBlocked = () => !isLinux && (account()?.keychain === "confirm" || account()?.keychain === "denied");
  const allowKeychain = () => openKeychainSheet(account()?.keychain === "denied", () => void refetch());
  const nextStart = () => isLinux && account()?.keychain === "not-remembered";
  const keyringCard = () => {
    if (!isLinux) return null;
    const k = account()?.keychain;
    if (k === "session-missing") return "missing" as const;
    if (k === "session-locked" || k === "denied") return "locked" as const;
    return null;
  };
  const tryAgain = async () => {
    setRetrying(true);
    const r = await call(commands.githubAllowKeychain());
    setRetrying(false);
    if (r.ok && r.data) mutate(r.data);
    else void refetch();
  };
  const subtitle = (a: GithubAccount | null | undefined) => {
    if (!a) return "Back up every version to a private repository you own.";
    if (nextStart()) return t("shell.keyring.nextStart");
    if (keychainBlocked()) return `@${a.login} · ${t("sync.keychain.paused")}`;
    if (isLinux && sessionOnly(a.keychain)) {
      return `@${a.login}${a.name ? ` · ${a.name}` : ""} · ${t("shell.keyring.signedInUntilQuit")}`;
    }
    if (a.needs_reconnect) return `@${a.login} · Your sign-in expired. Reconnect to keep backing up.`;
    return `@${a.login}${a.name ? ` · ${a.name}` : ""} · signed in`;
  };

  return (
    <SSection title={t("shell.settings.account.github")}>
      <SRow
        title={nextStart() || !account() ? "Connect GitHub" : "GitHub account"}
        subtitle={subtitle(account())}
        keywords="github backup sign in sign out switch login"
        error={error() ?? (flow().state === "failed" ? (flow() as { message: string }).message : null)}
        detail={
          <Switch>
            <Match when={flow().state === "starting"}>{t("shell.settings.account.opening")}</Match>
            <Match when={flow().state === "code" && (flow() as { code: string; copied: boolean })}>
              {(f) => (
                <>
                  {t("shell.settings.account.enterCode")} <span class={s.code}>{f().code}</span> {t("shell.settings.account.onGithub")}
                  {f().copied ? t("shell.settings.account.copied") : ""}
                </>
              )}
            </Match>
          </Switch>
        }
        control={
          <Show
            when={!busy()}
            fallback={
              <div class={s.controls}>
                <Spinner size={16} label={t("shell.settings.account.waiting")} />
                <Button variant="secondary" onClick={cancel}>
                  {t("shell.settings.account.cancel")}
                </Button>
              </div>
            }
          >
            <Show
              when={account() && !nextStart()}
              fallback={
                <Button variant="link" onClick={() => void signIn()}>
                  {nextStart()
                    ? t("shell.keyring.connectGithub")
                    : flow().state === "failed"
                      ? t("shell.settings.account.tryAgain")
                      : t("shell.settings.account.connect")}
                </Button>
              }
            >
              <div class={s.controls}>
                <Show when={keychainBlocked()}>
                  <Button variant="link" onClick={allowKeychain}>
                    {t("sync.keychain.allow")}
                  </Button>
                </Show>
                <Button variant="link" onClick={() => void signIn()}>
                  {account()?.needs_reconnect ? t("shell.settings.account.reconnect") : t("shell.settings.account.switchAccount")}
                </Button>
                <Button variant="link" tone="muted" onClick={() => void signOut()}>
                  {t("shell.settings.account.signOut")}
                </Button>
              </div>
            </Show>
          </Show>
        }
      />
      <Show when={keyringCard()}>
        {(state) => <KeyringCard state={state()} busy={retrying()} onTryAgain={() => void tryAgain()} />}
      </Show>
    </SSection>
  );
}

// ── Components ───────────────────────────────────────────────────────────────
const isBusy = (st: ComponentState) =>
  st.phase === "queued" ||
  st.phase === "downloading" ||
  st.phase === "verifying" ||
  st.phase === "installing";
const isInstalled = (c: ComponentStatus) =>
  c.state.phase === "installed" || c.state.phase === "update-available";

/**
 * Engine versions no known project pins (overview §10 GC). `components_status`
 * reports one row per id (its installed version), so only that version can be
 * found here; it is removed with `components_remove("typst-engine@<version>")`.
 */
export function unusedEngines(
  list: ComponentStatus[],
  pinned: Set<string>,
  latest: string | null,
): ComponentStatus[] {
  return list.filter(
    (c) =>
      c.id.startsWith("typst-engine") &&
      isInstalled(c) &&
      !c.bundled &&
      c.installed_version !== null &&
      !pinned.has(c.installed_version) &&
      c.installed_version !== latest,
  );
}

function ComponentsSection() {
  // Never throw from the fetcher: reading an errored resource throws during render.
  const [loadError, setLoadError] = createSignal<string | null>(null);
  const [overview, { refetch }] = createResource(async () => {
    const r = await call(commands.componentsStatus());
    setLoadError(r.ok ? null : r.error.message);
    return r.ok ? r.data : null;
  });
  useScreenReady(() => !overview.loading);
  /** Live state from install channels, layered over the fetched status. */
  const [live, setLive] = createSignal<Record<string, ComponentState>>({});
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const [freeResult, setFreeResult] = createSignal<string | null>(null);
  const [freeing, setFreeing] = createSignal(false);

  onMount(() => {
    if (!inTauri) return;
    let un: (() => void) | undefined;
    void events.componentsChanged.listen(() => void refetch()).then((u) => (un = u));
    onCleanup(() => un?.());
  });

  const stateOf = (c: ComponentStatus): ComponentState => live()[c.id] ?? c.state;

  const install = async (id: string) => {
    setErrors((e) => ({ ...e, [id]: null }));
    setLive((l) => ({ ...l, [id]: { phase: "queued" } }));
    const channel = new Channel<InstallProgress>();
    channel.onmessage = (p) => setLive((l) => ({ ...l, [p.id]: p.state }));
    const r = await call(commands.componentsInstall([id], channel));
    if (!r.ok) setLive((l) => ({ ...l, [id]: { phase: "failed", reason: r.error.message } }));
    await refetch();
    // Keep a failure visible; otherwise trust the refreshed status.
    setLive((l) => {
      const { [id]: st, ...rest } = l;
      return st?.phase === "failed" ? l : rest;
    });
  };

  const remove = async (id: string) => {
    setErrors((e) => ({ ...e, [id]: null }));
    const r = await call(commands.componentsRemove(id));
    if (!r.ok) setErrors((e) => ({ ...e, [id]: errorText(r.error) }));
    await refetch();
  };

  const freeUpSpace = async () => {
    const o = overview();
    if (!o) return;
    const pinned = new Set(projects.list.map((p) => p.engine_version));
    const unused = unusedEngines(o.components, pinned, o.latest_typst);
    if (unused.length === 0) {
      setFreeResult(
        "Nothing to remove: every installed Typst version is used by a project or is the latest.",
      );
      return;
    }
    setFreeing(true);
    let freed = 0;
    for (const c of unused) {
      const r = await call(commands.componentsRemove(`${c.id}@${c.installed_version}`));
      if (r.ok) freed += c.installed_size;
    }
    setFreeing(false);
    setFreeResult(`Freed ${formatBytes(freed)}.`);
    await refetch();
  };

  const subtitleOf = (c: ComponentStatus) => {
    const parts = [
      c.detail,
      isInstalled(c) ? `${formatBytes(c.installed_size)} on disk` : `${formatBytes(c.size)} download`,
    ];
    if (c.state.phase === "update-available") parts.push(`${c.version} available`);
    return parts.filter(Boolean).join(" · ");
  };

  return (
    <SSection title={t("shell.settings.account.components")}>
      <Show when={loadError()}>
        <SRow
          title={t("shell.settings.account.components")}
          subtitle="Couldn't read the installed components."
          control={
            <Button variant="link" onClick={() => void refetch()}>
              {t("shell.settings.account.retry")}
            </Button>
          }
        />
      </Show>
      <For each={overview()?.components ?? []}>
        {(c) => (
          <SRow
            title={c.label}
            subtitle={subtitleOf(c)}
            keywords="components downloads typst fonts styles templates engine"
            error={errors()[c.id]}
            control={
              <Switch>
                <Match when={isBusy(stateOf(c)) && stateOf(c)}>
                  {(st) => (
                    <div class={s.controls}>
                      <span class={s.muted}>
                        {st().phase === "downloading"
                          ? formatProgress(
                              (st() as { bytes: number }).bytes,
                              (st() as { total: number }).total,
                            )
                          : st().phase === "verifying"
                            ? "Verifying…"
                            : st().phase === "installing"
                              ? "Installing…"
                              : "Waiting…"}
                      </span>
                      <ProgressBar
                        class={s.progress}
                        height={4}
                        track="row"
                        label={`Downloading ${c.label}`}
                        value={
                          st().phase === "downloading"
                            ? (st() as { bytes: number }).bytes /
                              Math.max(1, (st() as { total: number }).total)
                            : undefined
                        }
                      />
                      <Button variant="secondary" onClick={() => void call(commands.componentsCancel(c.id))}>
                        {t("shell.settings.account.cancel")}
                      </Button>
                    </div>
                  )}
                </Match>
                <Match when={stateOf(c).phase === "failed"}>
                  <div class={s.controlsTight}>
                    <span class={s.danger} title={(stateOf(c) as { reason: string }).reason}>
                      {t("shell.settings.account.downloadFailed")}
                    </span>
                    <Button variant="link" onClick={() => void install(c.id)}>
                      {t("shell.settings.account.retry")}
                    </Button>
                  </div>
                </Match>
                <Match when={isInstalled({ ...c, state: stateOf(c) })}>
                  <div class={s.controls}>
                    <span class={s.mono}>{formatVersion(c.installed_version ?? c.version)}</span>
                    <Show when={stateOf(c).phase === "update-available"}>
                      <Button variant="link" onClick={() => void install(c.id)}>
                        {t("shell.settings.account.update")}
                      </Button>
                    </Show>
                    <Show when={!c.bundled}>
                      <Button variant="link" tone="muted" onClick={() => void remove(c.id)}>
                        {t("shell.settings.account.remove")}
                      </Button>
                    </Show>
                  </div>
                </Match>
                <Match when={true}>
                  <div class={s.controls}>
                    <span class={s.mono}>{formatVersion(c.version)}</span>
                    <Button variant="link" onClick={() => void install(c.id)}>
                      {t("shell.settings.account.install")}
                    </Button>
                  </div>
                </Match>
              </Switch>
            }
          />
        )}
      </For>
      <SRow
        title={t("shell.settings.account.freeUp")}
        subtitle={freeResult() ?? "Removes Typst versions that none of your projects use."}
        keywords="disk storage clean garbage remove unused engine versions"
        control={
          <Button
            variant="link"
            loading={freeing()}
            disabled={!overview()}
            onClick={() => void freeUpSpace()}
          >
            {t("shell.settings.account.freeUp")}
          </Button>
        }
      />
      <Show when={overview()?.offline}>
        <SRow
          title={t("shell.settings.account.offline")}
          subtitle="Showing the last known versions. Downloads resume when you're back online."
          keywords="network internet"
        />
      </Show>
    </SSection>
  );
}

export function AccountPane() {
  return (
    <>
      <ProfileSection />
      <GithubSection />
      <ComponentsSection />
    </>
  );
}
