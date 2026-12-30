/** "⌘E is used by Export PDF. Replace it?" (board 20C). Enter replaces, Esc goes back. */
import { Button } from "~/components/Button";
import { Popover } from "~/components/Popover";
import { t } from "~/i18n";
import type { Command } from "~/shell/keyboardMap";
import { joinNames } from "./model";
import s from "./shortcuts.module.css";

export type ReplacePromptProps = {
  anchor: HTMLElement;
  command: Command;
  others: Command[];
  keysLabel: string;
  willLoseAll: boolean;
  onReplace: () => void;
  onCancel: () => void;
  onEscape: () => void;
};

export function ReplacePrompt(props: ReplacePromptProps) {
  const names = () => joinNames(props.others.map((other) => other.label));
  const title = () =>
    t("shortcuts.replace.title", {
      keys: props.keysLabel,
      name: names(),
    });
  const body = () => {
    if (!props.willLoseAll) return t("shortcuts.replace.bodyLose", { name: names() });
    return props.others.length > 1
      ? t("shortcuts.replace.bodyNoShortcutMany", { names: names() })
      : t("shortcuts.replace.bodyNoShortcut", { name: names() });
  };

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
