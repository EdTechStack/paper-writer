/**
 * GitHub sign-in in the Keychain. Every update is a new app to macOS (ad-hoc
 * signature), so it asks once before Paper Writer may read the stored sign-in.
 * This sheet says so first, opens by itself once per launch while backups wait
 * (`keychain: "confirm"`), and is the retry after a Deny (Settings › Account).
 */
import { createEffect, createSignal, Show } from "solid-js";
import { Button, Eyebrow, Sheet, toast } from "~/components";
import { t } from "~/i18n";
import { call, commands } from "~/ipc/client";
import { isMac } from "~/lib/platform";
import { bootstrap } from "~/shell/stores";
import s from "./KeychainSheet.module.css";

const [open, setOpen] = createSignal(false);
const [denied, setDenied] = createSignal(false);
let shown = false;
let allowed: (() => void) | undefined;

/** `afterDeny`: macOS refused earlier this launch. `onAllowed` runs once access works. */
export function openKeychainSheet(afterDeny = false, onAllowed?: () => void) {
  shown = true;
  allowed = onAllowed;
  setDenied(afterDeny);
  setOpen(true);
}

/** Always mounted (`registerOverlay("github-keychain")`). */
export function KeychainSheetHost() {
  createEffect(() => {
    if (!shown && bootstrap()?.github?.keychain === "confirm") openKeychainSheet();
  });
  const [busy, setBusy] = createSignal(false);

  const allow = async () => {
    setBusy(true);
    const r = await call(commands.githubAllowKeychain());
    setBusy(false);
    if (!r.ok) {
      setDenied(true);
      return;
    }
    setOpen(false);
    allowed?.();
    toast.show({ title: t("sync.keychain.resumed"), tone: "success" });
  };

  return (
    <Sheet
      open={open()}
      onClose={() => setOpen(false)}
      onConfirm={() => void allow()}
      width={460}
      labelledBy="keychain-sheet-title"
    >
      <div class={s.body}>
        <header class={s.header}>
          <Eyebrow>{t("sync.keychain.eyebrow")}</Eyebrow>
          <h2 class={s.title} id="keychain-sheet-title">
            {denied() ? t("sync.keychain.deniedTitle") : t("sync.keychain.title")}
          </h2>
          <p class={s.text}>{denied() ? t("sync.keychain.deniedText") : t("sync.keychain.text")}</p>
        </header>
        <Show when={isMac}>
          <ol class={s.steps}>
            <li>{t("sync.keychain.stepPassword")}</li>
            <li>
              {t("sync.keychain.stepClick")} <strong>{t("sync.keychain.alwaysAllow")}</strong>
            </li>
          </ol>
          <p class={s.note}>{t("sync.keychain.note")}</p>
        </Show>
        <div class={s.footer}>
          <Button variant="secondary" onClick={() => setOpen(false)}>
            {t("sync.keychain.later")}
          </Button>
          <Button loading={busy()} onClick={() => void allow()}>
            <Show when={denied()} fallback={t("sync.keychain.continue")}>
              {t("sync.keychain.tryAgain")}
            </Show>
          </Button>
        </div>
      </div>
    </Sheet>
  );
}
