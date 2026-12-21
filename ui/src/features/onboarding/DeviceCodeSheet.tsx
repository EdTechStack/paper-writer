import { createSignal, Match, Show, Switch } from "solid-js";
import { Button, Sheet, Spinner } from "~/components";
import { CheckBold, GitHub } from "~/design/icons";
import { cancelSignIn, flow, sheetOpen } from "./deviceFlow";
import { t } from "~/i18n";
import s from "./DeviceCodeSheet.module.css";

/** "ABCD1234" → "ABCD-1234" (GitHub shows the code with a dash). */
export function formatUserCode(code: string): string {
  const c = code.replace(/[^A-Za-z0-9]/g, "").toUpperCase();
  return c.length === 8 ? `${c.slice(0, 4)}-${c.slice(4)}` : code.toUpperCase();
}

/**
 * GitHub device-code sheet (design gap, overview §1.3): the 8-character code
 * in the UI font (DM Sans) 28 px tabular, "Copied to clipboard", the browser opens automatically,
 * spinner "Waiting for GitHub…", Cancel. Driven by `github_sign_in` events.
 */
export function DeviceCodeSheet() {
  const [copiedHere, setCopiedHere] = createSignal(false);
  const code = () => {
    const f = flow();
    return f.phase === "code" ? f : null;
  };
  const host = () => {
    const c = code();
    if (!c) return "github.com/login/device";
    try {
      const u = new URL(c.code.verification_uri);
      return `${u.host}${u.pathname}`;
    } catch {
      return c.code.verification_uri;
    }
  };
  const copy = async () => {
    const c = code();
    if (!c) return;
    try {
      await navigator.clipboard.writeText(c.code.user_code);
      setCopiedHere(true);
    } catch {
      setCopiedHere(false);
    }
  };

  return (
    <Sheet open={sheetOpen()} onClose={cancelSignIn} width={420} label={t("shell.onboarding.device.title")}>
      <div class={s.body}>
        <span class={s.mark}>
          <GitHub size={20} color="var(--c-text)" />
        </span>
        <h2 class={s.title}>{t("shell.onboarding.device.heading")}</h2>
        <p class={s.subtitle}>
          {t("shell.onboarding.device.subtitleBefore")} <span class={s.host}>{host()}</span>{" "}
          {t("shell.onboarding.device.subtitleAfter")}
        </p>
        <div class={s.code} classList={{ [s.pending!]: !code() }} aria-live="polite">
          {code() ? formatUserCode(code()!.code.user_code) : "····-····"}
        </div>
        <div class={s.status}>
          <Switch>
            <Match when={!code()}>
              <Spinner size={14} label={t("shell.onboarding.device.contacting")} />
              <span>{t("shell.onboarding.device.contactingShort")}</span>
            </Match>
            <Match when={code()}>
              <Show
                when={code()!.copied || copiedHere()}
                fallback={
                  <button type="button" class={s.copy} onClick={() => void copy()}>
                    {t("shell.onboarding.device.copy")}
                  </button>
                }
              >
                <span class={s.copied}>
                  <CheckBold size={12} />
                  {t("shell.onboarding.device.copied")}
                </span>
              </Show>
              <span class={s.dot} aria-hidden="true">
                ·
              </span>
              <Spinner size={14} label={t("shell.onboarding.device.waiting")} />
              <span>{t("shell.onboarding.device.waitingShort")}</span>
            </Match>
          </Switch>
        </div>
        <Button variant="secondary" size={30} class={s.cancel} onClick={cancelSignIn}>
          {t("shell.onboarding.device.cancel")}
        </Button>
      </div>
    </Sheet>
  );
}
