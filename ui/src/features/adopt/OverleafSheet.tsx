/**
 * 00P-tex Import from Overleaf (06b): zip or git, copy only. Dropping or
 * choosing a zip starts at once (the Zip tab has only Cancel); a successful
 * import swaps into the Set up LaTeX project sheet.
 */
import { Channel } from "@tauri-apps/api/core";
import { createEffect, createSignal, on, onMount, Show, untrack } from "solid-js";
import { Button, Checkbox, DropZone, Eyebrow, ProgressBar, SegmentedControl, Sheet } from "~/components";
import { call, commands, inTauri, type AppError, type CloneProgress, type OverleafTokenState } from "~/ipc/client";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { bootstrap } from "~/shell/stores";
import { nativeName } from "~/lib/paths";
import { prettyPath } from "~/features/projects/newProjectForm";
import { cloneOverleaf, discardOverleaf, finishOverleafImport, importOverleafZip } from "./flow";
import {
  closeOverleafSheet,
  overleafOpen,
  overleafSeed,
  type OverleafErrorField,
  type OverleafPhase,
  type OverleafTab,
} from "./request";
import s from "./OverleafSheet.module.css";

const MB = 1 << 20;

/** Always mounted (`registerOverlay("overleaf-import")`). */
export function OverleafSheetHost() {
  return (
    <Sheet
      open={overleafOpen()}
      onClose={closeOverleafSheet}
      width={560}
      top="216px"
      labelledBy="overleaf-title"
      class={s.sheet}
    >
      <Show when={overleafOpen()}>
        <Body seed={untrack(() => overleafSeed())} />
      </Show>
    </Sheet>
  );
}

type FieldError = { field: OverleafErrorField; message: string } | null;

function Body(props: { seed: ReturnType<typeof overleafSeed> }) {
  const seed = untrack(() => props.seed);
  const [tab, setTab] = createSignal<OverleafTab>(seed?.tab ?? "zip");
  const [url, setUrl] = createSignal(seed?.url ?? "");
  const [token, setToken] = createSignal(seed?.token ?? "");
  const [remember, setRemember] = createSignal(seed?.remember ?? true);
  const [tokenState, setTokenState] = createSignal<OverleafTokenState>(
    seed?.tokenState ?? (seed?.tokenSaved ? "saved" : "none"),
  );
  const tokenSaved = () => tokenState() === "saved" || tokenState() === "session";
  const [unlocking, setUnlocking] = createSignal(false);
  const [tokenChecked, setTokenChecked] = createSignal(!inTauri || !!seed);
  const [zipName, setZipName] = createSignal<string | null>(seed?.zipName ?? null);
  const [phase, setPhase] = createSignal<OverleafPhase>(seed?.phase ?? { kind: "idle" });
  const [error, setError] = createSignal<FieldError>(seed?.error ?? null);
  const [cancelled, setCancelled] = createSignal(false);

  const busy = () => phase().kind === "copying";
  const copyTitle = () => {
    const p = phase();
    return p.kind === "copying" ? p.title : "";
  };
  const copyBytes = () => {
    const p = phase();
    return p.kind === "copying" ? p.bytes : null;
  };
  const canImport = () => !busy() && url().trim().length > 0 && (token().trim().length > 0 || tokenSaved());
  const savesTo = () => prettyPath(bootstrap()?.settings?.general?.default_project_location);

  useScreenReady(tokenChecked);

  // Esc / scrim close while an import runs means cancel: drop the half copy
  // when the command resolves.
  createEffect(
    on(overleafOpen, (open) => {
      if (!open) setCancelled(true);
    }),
  );

  onMount(async () => {
    if (seed || !inTauri) return;
    const r = await call(commands.overleafTokenState());
    if (r.ok) setTokenState(r.data);
    setTokenChecked(true);
  });

  const unlockKeyring = async () => {
    setUnlocking(true);
    const r = await call(commands.overleafUnlockToken());
    setUnlocking(false);
    if (r.ok) setTokenState(r.data);
  };

  const setFieldError = (field: OverleafErrorField, message: string) => setError({ field, message });

  const chooseZip = async () => {
    if (busy()) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ multiple: false, title: "Choose an Overleaf zip", filters: [{ name: "Zip", extensions: ["zip"] }] });
    if (typeof picked === "string") void startZip(picked);
  };

  /** DOM drop from the webview: Tauri adds the absolute `path` to dropped files. */
  const dropped = (files: File[]) => {
    const path = (files[0] as File & { path?: string })?.path;
    if (path) void startZip(path);
    else setFieldError("zip", "Use Choose File… to pick the zip.");
  };

  const startZip = async (path: string) => {
    if (busy()) return;
    const name = nativeName(path);
    setCancelled(false);
    setError(null);
    setZipName(name);
    setPhase({ kind: "copying", title: name.replace(/\.zip$/i, ""), bytes: null, total: null });
    const r = await importOverleafZip(path);
    if (cancelled()) {
      if (r.ok) discardOverleaf(r.data.path);
      setPhase({ kind: "idle" });
      return;
    }
    if (!r.ok) {
      setPhase({ kind: "idle" });
      setFieldError("zip", r.error.message);
      return;
    }
    finishOverleafImport(r.data);
  };

  const startGit = async () => {
    if (!canImport() || busy()) return;
    const link = url().trim();
    if (!link.startsWith("https://git.overleaf.com/") && !link.startsWith("https://www.overleaf.com/project/")) {
      setFieldError("link", t("shell.overleaf.linkError"));
      return;
    }
    setCancelled(false);
    setError(null);
    const title = link.replace(/\/$/, "").split("/").pop() || "Overleaf project";
    setPhase({ kind: "copying", title, bytes: 0, total: null });
    let channel: Channel<CloneProgress>;
    try {
      channel = new Channel<CloneProgress>();
    } catch {
      channel = undefined as unknown as Channel<CloneProgress>;
    }
    if (channel) {
      channel.onmessage = (e) => {
        if (e.state === "downloading") {
          setPhase({ kind: "copying", title, bytes: e.received_bytes, total: null });
        } else if (e.state === "checking-out") {
          setPhase({ kind: "copying", title, bytes: null, total: null });
        }
      };
    }
    // A saved token means "use the Keychain"; the empty field stays empty.
    const sent = token().trim().length > 0 ? token().trim() : tokenSaved() ? null : token().trim();
    const r = await cloneOverleaf(link, sent, remember(), channel);
    if (cancelled()) {
      if (r.ok) discardOverleaf(r.data.path);
      setPhase({ kind: "idle" });
      return;
    }
    if (!r.ok) {
      setPhase({ kind: "idle" });
      showError(r.error);
      return;
    }
    finishOverleafImport(r.data);
  };

  const showError = (e: AppError) => {
    const looksAuth = e.kind === "Auth" || /token|credential|password/i.test(e.message);
    setFieldError(looksAuth ? "token" : "general", e.message);
  };

  const cancelCopy = () => {
    // No abort command in the contract: stop the UI now, remove the half copy
    // when the running import resolves.
    setCancelled(true);
    closeOverleafSheet();
  };

  return (
    <div class={s.body}>
      <header class={s.header}>
        <Eyebrow variant="sheet" as="span">
          {t("shell.newProject.eyebrow")}
        </Eyebrow>
        <h2 class={s.title} id="overleaf-title">
          {t("shell.overleaf.title")}
        </h2>
        <p class={s.subtitle}>{t("shell.overleaf.subtitle")}</p>
      </header>

      <Show
        when={!busy()}
        fallback={
          <div class={s.copying}>
            <div class={s.copyCard}>
              <div class={s.copyLine}>
                <svg width="14" height="14" viewBox="0 0 20 20" aria-hidden="true" class={s.spinner}>
                  <circle cx="10" cy="10" r="8" fill="none" stroke="var(--c-accent-tint-1)" stroke-width="2.4" />
                  <path d="M10 2a8 8 0 0 1 8 8" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
                </svg>
                <div class={s.copyText}>
                  {t("shell.overleaf.copying")} <span class={s.copyName}>· {copyTitle()}</span>
                </div>
                <Show when={copyBytes() != null}>
                  <div class={s.copyAmount}>{amount(phase())}</div>
                </Show>
              </div>
              <ProgressBar
                value={progress(phase())}
                indeterminate={progress(phase()) === undefined}
                height={4}
                track="row"
                label={t("shell.overleaf.copying")}
              />
            </div>
            <div class={s.copyFooter}>
              <Button variant="secondary" size={30} onClick={cancelCopy}>
                {t("shell.overleaf.cancel")}
              </Button>
            </div>
          </div>
        }
      >
        <div class={s.tabs}>
          <SegmentedControl
            label={t("shell.overleaf.tabs")}
            variant="compact"
            class={s.segment}
            value={tab()}
            options={[
              { value: "zip", label: t("shell.overleaf.zipTab") },
              { value: "git", label: t("shell.overleaf.gitTab") },
            ]}
            onChange={(v) => {
              setTab(v);
              setError(null);
            }}
          />
        </div>

        <Show
          when={tab() === "zip"}
          fallback={
            <div class={s.gitBody}>
              <div class={s.group}>
                <label class={s.fieldLabel} for="overleaf-url">
                  {t("shell.overleaf.gitLink")}
                </label>
                <input
                  id="overleaf-url"
                  class={s.input}
                  classList={{ [s.invalid!]: error()?.field === "link" }}
                  value={url()}
                  onInput={(e) => {
                    setUrl(e.currentTarget.value);
                    if (error()?.field === "link") setError(null);
                  }}
                  placeholder="https://git.overleaf.com/…"
                  spellcheck={false}
                  autocomplete="off"
                  data-autofocus
                />
                <Show when={error()?.field === "link"}>
                  <div class={s.fieldError} role="alert">
                    {error()!.message}
                  </div>
                </Show>
              </div>

              <div class={s.group}>
                <div class={s.labelRow}>
                  <label class={s.fieldLabel} for="overleaf-token">
                    {t("shell.overleaf.token")}
                  </label>
                  <button type="button" class={s.findLink} onClick={() => void call(commands.githubOpenUrl("https://www.overleaf.com/user/settings"))}>
                    {t("shell.overleaf.whereToken")}
                  </button>
                </div>
                <input
                  id="overleaf-token"
                  type="password"
                  class={s.input}
                  classList={{ [s.invalid!]: error()?.field === "token" }}
                  value={token()}
                  onInput={(e) => {
                    setToken(e.currentTarget.value);
                    if (error()?.field === "token") setError(null);
                  }}
                  placeholder={
                    tokenState() === "saved"
                      ? t("shell.overleaf.savedInKeychain")
                      : tokenState() === "session"
                        ? t("shell.overleaf.keptUntilQuit")
                        : ""
                  }
                  spellcheck={false}
                  autocomplete="off"
                />
                <Show when={tokenState() === "locked" && error()?.field !== "token"}>
                  <div class={s.labelRow}>
                    <div class={s.rememberHint}>{t("shell.overleaf.keyringLocked")}</div>
                    <button type="button" class={s.findLink} disabled={unlocking()} onClick={() => void unlockKeyring()}>
                      {t("shell.overleaf.unlockKeyring")}
                    </button>
                  </div>
                </Show>
                <Show when={error()?.field === "token"}>
                  <div class={s.fieldError} role="alert">
                    {error()!.message}
                  </div>
                </Show>
              </div>

              <div class={s.remember}>
                <Checkbox checked={remember()} onChange={setRemember} disabled={tokenSaved()}>
                  {t("shell.overleaf.remember")}
                </Checkbox>
                <div class={s.rememberHint}>{t("shell.overleaf.gitHint")}</div>
              </div>
            </div>
          }
        >
          <div class={s.zipBody}>
            <DropZone
              label={t("shell.overleaf.dropLabel")}
              onActivate={() => void chooseZip()}
              onFiles={dropped}
              class={s.drop}
              style={
                error()?.field === "zip"
                  ? { "border-color": "var(--c-danger)", background: "var(--c-danger-tint, #fff7f6)" }
                  : undefined
              }
            >
              <svg width="28" height="28" viewBox="0 0 20 20" aria-hidden="true" class={s.zipIcon}>
                <path d="M5.5 2.75h5.6l3.65 3.65v9.1c0 .97-.78 1.75-1.75 1.75h-7.5c-.97 0-1.75-.78-1.75-1.75V4.5c0-.97.78-1.75 1.75-1.75z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" />
                <path d="M11 2.9v3.6h3.6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" />
                <path d="M8 5h1.2M8 7h1.2M8 9h1.2M7.6 11h2v2h-2z" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" />
              </svg>
              <div class={s.dropText}>{t("shell.overleaf.drop")}</div>
              <div class={s.dropOr}>{t("shell.overleaf.or")}</div>
              <span class={s.choose}>{t("shell.overleaf.chooseFile")}</span>
            </DropZone>
            <Show when={zipName() && error()?.field === "zip"}>
              <div class={s.zipRow}>
                <span class={s.zipName}>{zipName()}</span>
                <button type="button" class={s.findLink} onClick={() => void chooseZip()}>
                  {t("shell.overleaf.chooseAnother")}
                </button>
              </div>
            </Show>
            <Show when={error()?.field === "zip"}>
              <div class={s.fieldError} role="alert">
                {error()!.message}
              </div>
            </Show>
            <Show when={error()?.field === "general"}>
              <div class={s.fieldError} role="alert">
                {error()!.message}
              </div>
            </Show>
            <div class={s.dropHint}>{t("shell.overleaf.howTo")}</div>
          </div>
        </Show>

        <footer class={s.footer}>
          <div class={s.saves}>
            {t("shell.overleaf.savesTo")} <span class={s.path}>{savesTo()}</span>
          </div>
          <Button variant="secondary" size={30} onClick={closeOverleafSheet}>
            {t("shell.overleaf.cancel")}
          </Button>
          <Show when={tab() === "git"}>
            <Button size={30} disabled={!canImport()} onClick={() => void startGit()}>
              {t("shell.overleaf.import")}
            </Button>
          </Show>
        </footer>
      </Show>
    </div>
  );
}

function progress(p: OverleafPhase): number | undefined {
  if (p.kind !== "copying" || p.bytes == null || !p.total) return undefined;
  return Math.min(1, Math.max(0, p.bytes / p.total));
}

function amount(p: OverleafPhase): string {
  if (p.kind !== "copying" || p.bytes == null) return "";
  const mb = (bytes: number) => (bytes / MB).toFixed(1).replace(/\.0$/, "");
  return p.total ? `${mb(p.bytes)} of ${mb(p.total)} MB` : `${mb(p.bytes)} MB`;
}
