/**
 * Linux 17B "No keyring" notice (approved board). Shown only after sign-in,
 * where the account is shown: the grey card in Settings › Account and the quiet
 * line under the account in the 00K backup sheet and 11F onboarding step.
 * No alarm colours; writing is never blocked.
 */
import { call, commands } from "~/ipc/client";
import { t } from "~/i18n";
import { openExternal } from "~/features/preview/platform";
import s from "./KeyringNotice.module.css";

/** Open the user guide page `linux-keyring` (same docs helper as other help links). */
export async function openKeyringGuide(): Promise<void> {
  const r = await call(commands.helpPageUrl("linux-keyring"));
  if (r.ok) await openExternal(r.data);
}

function KeyIcon() {
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true" class={s.icon}>
      <circle cx="6" cy="12" r="3.1" fill="none" stroke="currentColor" stroke-width="1.2" />
      <path
        d="M8.2 9.8L14.8 3.2M12 6l2.2 2.2M14.2 3.8l1 1"
        fill="none"
        stroke="currentColor"
        stroke-width="1.2"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
  );
}

/** The grey card in Settings › Account: How to install + Try again. */
export function KeyringCard(props: {
  state: "missing" | "locked";
  busy?: boolean;
  onTryAgain: () => void;
}) {
  return (
    <div class={s.card} role="status">
      <KeyIcon />
      <div class={s.text}>
        <span class={s.title}>{t("shell.keyring.cardTitle")}</span>
        <span class={s.subtitle}>
          {props.state === "missing" ? t("shell.keyring.noKeyring") : t("shell.keyring.locked")}
        </span>
      </div>
      <div class={s.actions}>
        <button type="button" class={s.link} onClick={() => void openKeyringGuide()}>
          {t("shell.keyring.howToInstall")}
        </button>
        <button type="button" class={s.tryButton} disabled={props.busy} onClick={props.onTryAgain}>
          {t("shell.keyring.tryAgain")}
        </button>
      </div>
    </div>
  );
}

/** Quiet line under the account in the 00K backup sheet and 11F onboarding step. */
export function KeyringQuietLine() {
  return (
    <div class={s.quiet} role="status">
      {t("shell.keyring.quietLine")}{" "}
      <button type="button" class={s.quietLink} onClick={() => void openKeyringGuide()}>
        {t("shell.keyring.howToFix")}
      </button>
    </div>
  );
}

/** True when the account is shown with the session-only no-keyring state. */
export function showKeyringQuietLine(keychain: string | null | undefined): boolean {
  return keychain === "session-missing";
}

/** Account subtitle: "signed in until you quit" for session-only Linux sign-ins. */
export function sessionOnly(keychain: string | null | undefined): boolean {
  return keychain === "session-missing" || keychain === "session-locked";
}
