import { createContext, createEffect, onCleanup, Show, useContext, type JSX } from "solid-js";
import { Button } from "~/components";
import { AppMark } from "./AppMark";
import s from "./StepLayout.module.css";

/** Provided by the onboarding view for each rendered step page. */
export type PageContext = {
  id: string;
  /** Register the step's primary action (Enter triggers it); `null` while disabled/busy. */
  setPrimary: (run: (() => void) | null) => void;
};

export const PageCtx = createContext<PageContext>();

export type PrimaryAction = {
  label: string;
  onClick: () => void;
  icon?: JSX.Element;
  loading?: boolean;
  disabled?: boolean;
};

export type StepLayoutProps = {
  /** `96` 11A app icon · `40` app mark (11B–11F) · custom element (11G medallion). */
  mark: 96 | 40 | JSX.Element;
  title: JSX.Element;
  subtitle: JSX.Element;
  /** Stage content (600 wide column, 40 px below the title block). */
  children?: JSX.Element;
  primary: PrimaryAction;
  /** Under the primary button (secondary link / helper copy), 14 px gap. */
  below?: JSX.Element;
  /** Extra class on the content column. */
  contentClass?: string;
  /** With the browser card (21F) the step needs 40 px less air to keep the progress dots. */
  compact?: boolean;
};

/**
 * One onboarding stage (Paper 11A–11G "Stage"): mark slot (96 high, mark
 * bottom-aligned), title block (34/40 bold, 15/22 muted subtitle), content,
 * actions (280×40 primary + secondary link).
 */
export function StepLayout(props: StepLayoutProps) {
  const page = useContext(PageCtx);

  createEffect(() => {
    const p = props.primary;
    const inert = p.disabled || p.loading;
    const run = p.onClick;
    page?.setPrimary(inert ? null : run);
  });
  onCleanup(() => page?.setPrimary(null));

  const mark = () => {
    const m = props.mark;
    if (m === 96) return <AppMark size={96} />;
    if (m === 40) return <AppMark size={40} />;
    return m;
  };

  return (
    <div class={props.mark === 96 ? s.stageHero : `${s.stage} ${props.compact ? s.compact : ""}`}>
      <div class={s.markSlot}>{mark()}</div>
      <div class={s.titleBlock}>
        <h1 class={s.title}>{props.title}</h1>
        <p class={s.subtitle}>{props.subtitle}</p>
      </div>
      <Show when={props.children}>
        <div class={`${s.content} ${props.contentClass ?? ""}`}>{props.children}</div>
      </Show>
      <div class={s.actions}>
        <Button
          variant="primary"
          size={40}
          width={280}
          icon={props.primary.icon}
          loading={props.primary.loading}
          disabled={props.primary.disabled}
          onClick={() => props.primary.onClick()}
        >
          {props.primary.label}
        </Button>
        {props.below}
      </div>
    </div>
  );
}
