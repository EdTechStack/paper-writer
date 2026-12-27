/**
 * 09S "States — Write & export" board (Issue 5, approved artboard 1I7H-0).
 *
 * A design-harness view, never reachable from the app chrome: the deep link
 * `09S` shows the six write/export states next to each other exactly as in
 * Paper, so `scripts/screens.sh 09S` can compare the real components. The
 * states themselves are the real ones: the export empty state, the Paper pane
 * placeholder, the engine-missing card, the export sheet's inline error
 * footer, the empty folder drop zone and the waking preview.
 */
import { createSignal, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { Doc, ExportSmall, FolderSmall } from "~/design/icons";
import { Spinner } from "~/components/Spinner";
import { SHORTCUTS } from "~/shell/shortcuts";
import s from "./StatesBoard.module.css";

const [open, setOpen] = createSignal(false);

/** Show the board (deep link `09S`). */
export function showWriteStates() {
  setOpen(true);
}
export function hideWriteStates() {
  setOpen(false);
}

function Frame(props: { label: string; children: JSX.Element; height: 360 | 307 }) {
  return (
    <div class={s.frame} role="group" aria-label={props.label}>
      <div class={s.frameLabel}>{props.label}</div>
      <div class={s.card} style={{ height: `${props.height}px` }}>
        <div class={s.inner}>{props.children}</div>
      </div>
    </div>
  );
}

function EmptyIcon(props: { children: JSX.Element }) {
  return <div class={s.icon}>{props.children}</div>;
}

/** 09S board: six frames in the artboard's two rows. */
export function StatesBoard() {
  useScreenReady(() => true);
  return (
    <Show when={open()}>
      <Portal>
        <div class={s.board} role="region" aria-label={t("states.write.title")}>
          <div class={s.header}>
            <div class={s.title}>{t("states.write.title")}</div>
            <div class={s.subtitle}>{t("states.write.subtitle")}</div>
          </div>
          <div class={s.row}>
            <Frame label={t("states.write.exportEmpty")} height={360}>
              <div class={s.exportPane}>
                <div class={s.paneHead}>
                  <div class={s.paneTitles}>
                    <div class={s.paneTitle}>{t("export.title")}</div>
                    <div class={s.paneSub}>{t("export.noExports")}</div>
                  </div>
                </div>
                <div class={s.center}>
                  <EmptyIcon>
                    <ExportSmall />
                  </EmptyIcon>
                  <div class={s.emptyCopy}>{t("states.write.exportEmptyBody")}</div>
                  <div class={s.emptyAction}>
                    <span class={s.primarySmall}>{t("states.write.exportPdfEllipsis")}</span>
                    <Show when={SHORTCUTS["export.pdf"]}>{(key) => <span class={s.shortcut}>{key()}</span>}</Show>
                  </div>
                </div>
              </div>
            </Frame>
            <Frame label={t("states.write.paperEmpty")} height={360}>
              <div class={s.canvasPane}>
                <div class={s.canvasHead}>
                  <span class={s.paneTitle}>{t("write.pane.paper")}</span>
                </div>
                <div class={s.center}>
                  <EmptyIcon>
                    <Doc size={18} />
                  </EmptyIcon>
                  <div class={s.emptyTitle}>{t("states.write.noPaper")}</div>
                  <div class={s.emptyBodyNarrow}>{t("states.write.noPaperBody")}</div>
                </div>
              </div>
            </Frame>
            <Frame label={t("states.write.engineMissing")} height={360}>
              <div class={s.canvasPane}>
                <div class={s.canvasHead}>
                  <span class={s.paneTitle}>{t("preview.title")}</span>
                </div>
                <div class={s.centerCard}>
                  <div class={s.cardTitle}>{t("states.write.engineTitle")}</div>
                  <div class={s.cardBody}>{t("states.write.engineBody")}</div>
                  <div class={s.errorRow}>
                    <span class={s.errorText}>{t("states.write.downloadFailed")}</span>
                    <span class={s.dot}>·</span>
                    <span class={s.link}>{t("states.write.retry")}</span>
                  </div>
                </div>
              </div>
            </Frame>
          </div>
          <div class={s.row}>
            <Frame label={t("states.write.sheetFailed")} height={307}>
              <div class={s.sheetPane}>
                <div class={s.sheetCard}>
                  <div class={s.sheetLabel}>{t("states.write.compileErrorsLabel")}</div>
                  <div class={s.sheetRow}>
                    <div class={s.sheetText}>
                      <div class={s.errorLine}>
                        <span class={s.redDot} />
                        <span class={s.errorText}>{t("states.write.compileErrors")}</span>
                        <span class={s.dot}>·</span>
                        <span class={s.link}>{t("states.write.showErrors")}</span>
                      </div>
                      <div class={s.sheetSub}>{t("states.write.compileErrorsBody")}</div>
                    </div>
                    <span class={s.cancel}>{t("write.prompt.cancel")}</span>
                    <span class={s.primary}>{t("export.export")}</span>
                  </div>
                </div>
                <div class={s.sheetCard}>
                  <div class={s.sheetLabel}>{t("states.write.diskFullLabel")}</div>
                  <div class={s.sheetRow}>
                    <div class={s.sheetText}>
                      <div class={s.errorLine}>
                        <span class={s.redDot} />
                        <span class={s.errorText}>{t("states.write.diskFull")}</span>
                        <span class={s.dot}>·</span>
                        <span class={s.link}>{t("export.tryAgain")}</span>
                      </div>
                      <div class={s.sheetSub}>{t("states.write.diskFullBody")}</div>
                    </div>
                    <span class={s.cancel}>{t("write.prompt.cancel")}</span>
                    <span class={s.primary}>{t("export.export")}</span>
                  </div>
                </div>
              </div>
            </Frame>
            <Frame label={t("states.write.folderEmpty")} height={307}>
              <div class={s.folderPane}>
                <div class={s.folderHead}>
                  <FolderSmall />
                  <span class={s.paneTitle}>{"figures"}</span>
                </div>
                <div class={s.folderBody}>
                  <div class={s.dropZone}>
                    <EmptyIcon>
                      <ExportSmall />
                    </EmptyIcon>
                    <div class={s.emptyTitle}>{t("states.write.folderEmptyTitle")}</div>
                    <div class={s.emptyBodyNarrow}>{t("states.write.folderEmptyBody")}</div>
                  </div>
                </div>
              </div>
            </Frame>
            <Frame label={t("states.write.engineWaking")} height={307}>
              <div class={s.canvasPane}>
                <div class={s.canvasHead}>
                  <span class={s.paneTitle}>{t("preview.title")}</span>
                  <span class={s.spacer} />
                  <span class={s.headMeta}>{t("states.write.pausedBackground")}</span>
                </div>
                <div class={s.wakeBody}>
                  <div class={s.skeleton}>
                    <div class={s.lineS} style={{ width: "80px" }} />
                    <div class={s.lineB} style={{ width: "130px" }} />
                    <div class={s.lineS} style={{ width: "160px" }} />
                    <div class={s.lineS} style={{ width: "150px" }} />
                    <div class={s.lineS} style={{ width: "160px" }} />
                    <div class={s.lineS} style={{ width: "110px" }} />
                  </div>
                  <div class={s.wakingPill}>
                    <Spinner size={12} tone="muted" />
                    <span class={s.wakingText}>{t("states.write.startingEngine")}</span>
                  </div>
                </div>
              </div>
            </Frame>
          </div>
        </div>
      </Portal>
    </Show>
  );
}
