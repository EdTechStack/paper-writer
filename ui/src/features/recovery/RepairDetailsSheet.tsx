/**
 * 03L "Show details": which file was damaged, that the last good copy was
 * restored, and where the damaged copy was kept (Show in Finder).
 */
import { Button, Eyebrow, SettingsRow, Sheet } from "~/components";
import { t } from "~/i18n";
import { fileName } from "./format";
import { revealRepairFile } from "./store";
import type { RepairNote } from "~/ipc/client";
import s from "./RepairDetailsSheet.module.css";

export function RepairDetailsSheet(props: {
  open: boolean;
  onClose: () => void;
  projectId: string;
  note: RepairNote;
}) {
  return (
    <Sheet open={props.open} onClose={props.onClose} width={560} labelledBy="repair-sheet-title">
      <div class={s.body}>
        <header class={s.header}>
          <Eyebrow variant="sheet" as="h2" id="repair-sheet-title">
            {t("recovery.repair.sheet.title")}
          </Eyebrow>
        </header>
        <section class={s.section}>
          <p class={s.intro}>{t("recovery.repair.sheet.intro")}</p>
        </section>
        <section class={s.section}>
          <div class={s.rows}>
            <SettingsRow
              title={t("recovery.repair.sheet.damaged")}
              control={<span class={s.path}>{fileName(props.note.path)}</span>}
            />
            <SettingsRow
              title={t("recovery.repair.sheet.restoredFrom")}
              control={<span class={s.path}>{fileName(props.note.restored_from)}</span>}
            />
            <SettingsRow
              title={t("recovery.repair.sheet.keptAs")}
              subtitle={props.note.damaged}
              control={
                <button
                  type="button"
                  class={s.reveal}
                  onClick={() => revealRepairFile(props.projectId, props.note.damaged)}
                >
                  {t("recovery.repair.sheet.showInFinder")}
                </button>
              }
            />
          </div>
        </section>
        <footer class={s.footer}>
          <Button variant="secondary" size={30} onClick={props.onClose}>
            {t("recovery.repair.sheet.close")}
          </Button>
        </footer>
      </div>
    </Sheet>
  );
}
