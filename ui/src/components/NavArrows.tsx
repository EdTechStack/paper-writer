import { ChevronLeft, ChevronRight } from "~/design/icons";
import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/keyboardMap";
import { IconButton } from "./IconButton";
import s from "./NavArrows.module.css";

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
        label={t("common.back", { back: SHORTCUTS["nav.back"]! })}
        icon={<ChevronLeft />}
        disabled={!props.canBack}
        onClick={() => props.onBack()}
      />
      <IconButton
        variant="nav"
        label={t("common.forward", { forward: SHORTCUTS["nav.forward"]! })}
        icon={<ChevronRight />}
        disabled={!props.canForward}
        onClick={() => props.onForward()}
      />
    </div>
  );
}
