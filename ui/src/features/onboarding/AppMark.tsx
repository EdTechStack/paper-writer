import { appIconSrc } from "~/features/settings/appIcon";
import s from "./AppMark.module.css";

/**
 * The app icon tile on the onboarding stage: 96 px on 11A ("Icon · Default"),
 * 40 px from 11B on. The artwork is the chosen app icon (Issue 6c,
 * `/brand/app-icon-<id>.svg`), which already carries its rim and shadow; the
 * stage shadow around it is from Paper.
 */
export function AppMark(props: { size: 96 | 40 }) {
  return (
    <span class={props.size === 96 ? s.lg : s.sm} aria-hidden="true">
      <img class={s.img} src={appIconSrc()} alt="" draggable={false} />
    </span>
  );
}
