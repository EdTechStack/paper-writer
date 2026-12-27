/** "⌘E is used by Export PDF. Replace it?" (board 20C). Enter replaces, Esc goes back. */
import { Button } from "~/components/Button";
import { Popover } from "~/components/Popover";
import { t } from "~/i18n";
import type { Command } from "~/shell/keyboardMap";
import { plainLabel } from "./model";
import s from "./shortcuts.module.css";

export type ReplacePromptProps = {
  anchor: HTMLElement;
  command: Command;
  other: Command;
  keysLabel: string;
  willLoseAll: boolean;
  onReplace: () => void;
  onCancel: () => void;
  onEscape: () => void;
};

export function ReplacePrompt(props: ReplacePromptProps) {
  const title = () =>
    t("shortcuts.replace.title", {
      keys: props.keysLabel,
      name: plainLabel(props.other.label),
    });
  const body = () =>
    props.willLoseAll
      ? t("shortcuts.replace.bodyNoShortcut", { name: plainLabel(props.other.label) })
      : t("shortcuts.replace.bodyLose", { name: plainLabel(props.other.label) });

  return (
    <Popover
      open
      onClose={props.onEscape}
      anchor={props.anchor}
      placement="bottom-end"
      offset={8}
      material="plain"
      width={344}
      class={s.replacePopover}
      label={title()}
    >
      <div class={s.replaceCard}>
        <p class={s.replaceTitle}>{title()}</p>
        <p class={s.replaceBody}>{body()}</p>
        <div class={s.replaceActions}>
          <Button variant="secondary" size={30} onClick={props.onCancel}>
            {t("shortcuts.replace.cancel")}
          </Button>
          <Button variant="primary" size={30} data-autofocus onClick={props.onReplace}>
            {t("shortcuts.replace.replace")}
          </Button>
        </div>
      </div>
    </Popover>
  );
}
