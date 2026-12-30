import { ChevronLeft, ChevronRight } from "~/design/icons";
import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
import { IconButton } from "./IconButton";
import s from "./NavArrows.module.css";

const backLabel = () => {
  const key = SHORTCUTS["nav.back"];
  return key ? t("common.back", { back: key }) : t("shell.action.back");
};
const forwardLabel = () => {
  const key = SHORTCUTS["nav.forward"];
  return key ? t("common.forward", { forward: key }) : t("shell.action.forward");
};

export type NavArrowsProps = {
  canBack: boolean;
  canForward: boolean;
  onBack: () => void;
  onForward: () => void;
  class?: string;
};

/** Back/forward pair in a white 30 px pill (02A): 26 px buttons, padding 4, gap 2. Disabled arrows use `--c-text-5`. */
export function NavArrows(props: NavArrowsProps) {
  return (
    <div role="group" aria-label={t("common.navigation")} class={props.class ? `${s.arrows} ${props.class}` : s.arrows}>
      <IconButton
        variant="nav"
        label={backLabel()}
        icon={<ChevronLeft />}
        disabled={!props.canBack}
        onClick={() => props.onBack()}
      />
      <IconButton
        variant="nav"
        label={forwardLabel()}
        icon={<ChevronRight />}
        disabled={!props.canForward}
        onClick={() => props.onForward()}
      />
    </div>
  );
}
