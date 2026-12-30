/**
 * "Set up Chrome / Edge / Search" (boards 21D, 21E): three steps with drawn
 * pictures, a live waiting footer, and the connected state. `BrowserChanged`
 * turns it connected by itself; after a minute the help list replaces the
 * footer line and the sheet keeps waiting.
 */
import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import { Sheet } from "~/components";
import { call, commands, type BrowserId } from "~/ipc/client";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import {
  checkConnection,
  connectionOf,
  connections,
  closeSheet,
  loadError,
  sheet,
  type SheetState,
} from "./store";
import {
  AddressPicture,
  ChooseFolderPicture,
  DevModeLeftPicture,
  DevModeRightPicture,
  DragPicture,
  LoadUnpackedPicture,
  SearchSettingsPicture,
} from "./SheetPictures";
import { CheckDisc, CloseGlyph, FolderGlyph, LockGlyph, PinGlyph, PuzzleGlyph, SpinnerRing } from "./icons";
import s from "./SetupSheet.module.css";

const FALLBACK: Record<BrowserId, { name: string; folder: string; address: string | null }> = {
  chrome: { name: "Chrome", folder: "Paper Writer for Chrome", address: "chrome://extensions" },
  edge: { name: "Edge", folder: "Paper Writer for Edge", address: "edge://extensions" },
  search: { name: "Search", folder: "Paper Writer for Search", address: null },
};

function info(id: BrowserId) {
  const c = connectionOf(id);
  return {
    name: c?.name ?? FALLBACK[id].name,
    folder: c?.folder_name ?? FALLBACK[id].folder,
    address: c?.extensions_address ?? FALLBACK[id].address,
  };
}

function Step(props: { n: number; title: string; desc: string; picture: JSX.Element; children?: JSX.Element }) {
  return (
    <div class={s.step}>
      {props.picture}
      <div class={s.stepHead}>
        <span class={s.number}>{props.n}</span>
        <span class={s.stepTitle}>{props.title}</span>
      </div>
      <div class={s.stepDesc}>{props.desc}</div>
      {props.children}
    </div>
  );
}

function FolderChip(props: { folder: string }) {
  return (
    <div class={s.chip}>
      <FolderGlyph width={22} height={18} />
      <span class={s.chipText}>{props.folder}</span>
    </div>
  );
}

function HelpList(props: { browser: BrowserId; name: string; folder: string }) {
  return (
    <div class={s.help} role="status">
      <div class={s.helpHead}>
        <SpinnerRing size={14} class={s.spin} />
        <span>{t("browser.sheet.helpTitle", { name: props.name })}</span>
      </div>
      <ul class={s.helpList}>
        <For
          each={
            props.browser === "search"
              ? [t("browser.sheet.helpSearchFolder", { folder: props.folder }), t("browser.sheet.helpSearchListed")]
              : [
                  t("browser.sheet.helpDevmode"),
                  t("browser.sheet.helpFolder"),
                  t("browser.sheet.helpListed"),
                  t("browser.sheet.helpLoadUnpacked"),
                ]
          }
        >
          {(line) => (
            <li class={s.helpItem}>
              <span class={s.bullet} aria-hidden="true" />
              <span>{line}</span>
            </li>
          )}
        </For>
      </ul>
    </div>
  );
}

export function SetupSheetHost() {
  const [last, setLast] = createSignal<SheetState | null>(null);
  createEffect(() => {
    const cur = sheet();
    if (cur) setLast(cur);
  });
  const current = () => sheet() ?? last();
  useScreenReady(() => !sheet() || connections() !== null || loadError() !== null);

  return (
    <Show when={current()}>
      <Sheet
        open={!!sheet()}
        onClose={closeSheet}
        width={824}
        label={current() ? t("browser.sheet.setUpTitle", { name: info(current()!.browser).name }) : t("browser.section.title")}
        class={s.sheet}
      >
        <SetupSheetContent state={current()!} open={!!sheet()} />
      </Sheet>
    </Show>
  );
}

function SetupSheetContent(props: { state: SheetState; open: boolean }) {
  const browser = () => props.state.browser;
  const conn = () => connectionOf(browser());
  const meta = () => info(browser());
  const connected = () => conn()?.state === "connected";
  const [help, setHelp] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [copied, setCopied] = createSignal(false);
  const [trying, setTrying] = createSignal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => {
    clearTimeout(timer);
    clearTimeout(copiedTimer);
  });

  createEffect(() => {
    const open = props.open && !!sheet();
    const state = props.state;
    const connectionState = connectionOf(state.browser)?.state;
    clearTimeout(timer);
    setHelp(false);
    if (!open) return;
    setError(null);
    setCopied(false);
    if (state.waitHelp) {
      setHelp(true);
      return;
    }
    if (connectionState === "waiting" || connectionState === "not-connected" || connectionState === "silent") {
      timer = setTimeout(() => setHelp(true), 60_000);
    }
  });

  // Search gives the extension its own id when it is loaded; the app looks for it on every
  // request, so that the extension's next try gets through.
  createEffect(() => {
    if (!props.open || browser() !== "search" || connected()) return;
    const poll = setInterval(() => void checkConnection(browser()), 2000);
    onCleanup(() => clearInterval(poll));
  });

  // A different browser opened in the same sheet: clear its errors.
  createEffect(() => {
    browser();
    setError(null);
    setCopied(false);
  });

  const copyAddress = async () => {
    setError(null);
    const r = await call(commands.browserCopyAddress(browser()));
    if (!r.ok) {
      setError(r.error.message);
      return;
    }
    setCopied(true);
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => setCopied(false), 2000);
  };

  const showFolder = async () => {
    setError(null);
    const r = await call(commands.browserShowFolder(browser()));
    if (!r.ok) setError(r.error.message);
  };

  const tryIt = async () => {
    setError(null);
    setTrying(true);
    const r = await call(commands.browserTry(browser()));
    setTrying(false);
    if (!r.ok) setError(r.error.message);
  };

  return (
    <div class={s.root}>
      <button type="button" class={s.close} aria-label={t("browser.sheet.close")} onClick={closeSheet}>
        <CloseGlyph size={12} />
      </button>

      <Show
        when={!connected()}
        fallback={
          <div class={s.connectedScroll}>
            <div class={s.connected}>
              <div class={s.medallion}>
                <CheckDisc size={24} />
              </div>
              <h2 class={s.connectedTitle}>{t("browser.sheet.connectedTitle", { name: meta().name })}</h2>
              <p class={s.connectedSubtitle}>{t("browser.sheet.connectedSubtitle")}</p>
              <div class={s.tip}>
                <span class={s.tipIcon}>
                  <PuzzleGlyph size={14} />
                </span>
                <span class={s.tipIcon}>
                  <PinGlyph size={14} />
                </span>
                <span>{t("browser.sheet.pinTip")}</span>
              </div>
              <div class={s.connectedActions}>
                <button type="button" class={s.pill} onClick={closeSheet}>
                  {t("browser.sheet.done")}
                </button>
                <button type="button" class={s.primary} disabled={trying()} onClick={() => void tryIt()}>
                  {t("browser.sheet.tryIt")}
                </button>
              </div>
              <div class={s.caption}>{t("browser.sheet.tryCaption")}</div>
              <Show when={error()}>
                <div class={s.error} role="alert">
                  {error()}
                </div>
              </Show>
            </div>
          </div>
        }
      >
        <div class={s.scroll}>
          <div class={s.body}>
            <div class={s.header}>
              <h2 class={s.title}>{t("browser.sheet.setUpTitle", { name: meta().name })}</h2>
              <div class={s.subtitle}>{t("browser.sheet.subtitle")}</div>
            </div>

            <Show when={browser() === "search"}>
              <div class={s.steps}>
                <Step
                  n={1}
                  title={t("browser.step.openSearchSettings")}
                  desc={t("browser.step.openSearchSettingsDesc")}
                  picture={<SearchSettingsPicture />}
                />
                <Step
                  n={2}
                  title={t("browser.step.loadUnpacked")}
                  desc={t("browser.step.loadUnpackedDesc")}
                  picture={<LoadUnpackedPicture />}
                />
                <Step
                  n={3}
                  title={t("browser.step.chooseFolder")}
                  desc={t("browser.step.chooseFolderDesc")}
                  picture={<ChooseFolderPicture folderName={meta().folder} />}
                >
                  <FolderChip folder={meta().folder} />
                  <div class={s.actionRow}>
                    <button type="button" class={s.primary} onClick={() => void showFolder()}>
                      {t("browser.sheet.showInFolder")}
                    </button>
                  </div>
                </Step>
              </div>
            </Show>

            <Show when={browser() !== "search"}>
              <div class={s.steps}>
                <Step
                  n={1}
                  title={t("browser.step.openExtensions")}
                  desc={browser() === "edge" ? t("browser.step.pasteEdge") : t("browser.step.pasteChrome")}
                  picture={<AddressPicture address={meta().address ?? "chrome://extensions"} />}
                >
                  <div class={s.chip}>
                    <span class={s.addressText}>{meta().address ?? "chrome://extensions"}</span>
                  </div>
                  <div class={s.actionRow}>
                    <button type="button" class={s.pill} onClick={() => void copyAddress()}>
                      {copied() ? t("browser.sheet.copied") : t("browser.sheet.copyAddress")}
                    </button>
                  </div>
                </Step>
                <Step
                  n={2}
                  title={t("browser.step.developerMode")}
                  desc={browser() === "edge" ? t("browser.step.edgeDevMode") : t("browser.step.chromeDevMode")}
                  picture={browser() === "edge" ? <DevModeLeftPicture /> : <DevModeRightPicture />}
                />
                <Step
                  n={3}
                  title={t("browser.step.dragFolder")}
                  desc={
                    browser() === "edge"
                      ? t("browser.step.edgeDrag", { folder: meta().folder })
                      : t("browser.step.chromeDrag")
                  }
                  picture={<DragPicture />}
                >
                  <FolderChip folder={meta().folder} />
                  <div class={s.actionRow}>
                    <button type="button" class={s.primary} onClick={() => void showFolder()}>
                      {t("browser.sheet.showInFolder")}
                    </button>
                  </div>
                </Step>
              </div>
            </Show>

            <Show when={error()}>
              <div class={s.error} role="alert">
                {error()}
              </div>
            </Show>

            <div class={s.privacy}>
              <span class={s.privacyIcon}>
                <LockGlyph size={13} />
              </span>
              <span>{t("browser.sheet.privacy")}</span>
            </div>
          </div>
        </div>

        <Show
          when={!help()}
          fallback={
            <div class={s.footerHelp}>
              <HelpList browser={browser()} name={meta().name} folder={meta().folder} />
              <button type="button" class={`${s.pill} ${s.finishHelp}`} onClick={closeSheet}>
                {t("browser.sheet.finishLater")}
              </button>
            </div>
          }
        >
          <div class={s.footer}>
            <SpinnerRing size={14} class={s.spin} />
            <span class={s.waitingText}>{t("browser.sheet.waiting", { name: meta().name })}</span>
            <span class={s.spacer} />
            <button type="button" class={s.pill} onClick={closeSheet}>
              {t("browser.sheet.finishLater")}
            </button>
          </div>
        </Show>
      </Show>
    </div>
  );
}
