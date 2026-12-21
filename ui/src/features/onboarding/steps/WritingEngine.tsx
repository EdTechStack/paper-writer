import { createSignal, onMount, type JSX } from "solid-js";
import { Pill, RadioGroup, type RadioOption } from "~/components";
import { Download } from "~/design/icons";
import { call, commands } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { approxSize, install, startInstall } from "../install";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { componentIdsFor, isFixture, onboarding, saveOnboarding, setOnboarding, type EngineChoice } from "../state";
import { t } from "~/i18n";
import s from "./WritingEngine.module.css";

type Engine = EngineChoice;

/** Design copy used when the manifest can't be reached (overview §10). */
export const TYPST_SIZE_FALLBACK = "≈ 40 MB";

function sizeLine(text: string, tone: "muted" | "faint"): JSX.Element {
  return (
    <span class={s.size}>
      <Download size={12} color={tone === "muted" ? "var(--c-text-3)" : "var(--c-text-4)"} />
      <span>{text}</span>
    </span>
  );
}

/** 11C How do you want to write? Typst, LaTeX or both, all installed for real. */
export function WritingEngine(props: StepProps) {
  const [loaded, setLoaded] = createSignal(isFixture() || !!install.plan);
  const [sizes, setSizes] = createSignal<Partial<Record<Engine, number>>>({});
  useScreenReady(loaded);

  /** Sum the plan's rows for `ids` (fixture plan or a loaded one). */
  const plannedSize = (ids: string[]): number | null => {
    const plan = install.plan;
    if (!plan) return null;
    const rows = ids.map((id) => plan.items.find((item) => item.id === id)).filter((row) => !!row);
    if (rows.length === 0) return null;
    return rows.reduce((sum, row) => sum + row!.size, 0);
  };

  onMount(async () => {
    if (isFixture()) {
      const next: Partial<Record<Engine, number>> = {};
      for (const engine of ["typst", "latex", "both"] as const) {
        const size = plannedSize(componentIdsFor(engine, onboarding.match));
        if (size && size > 0) next[engine] = size;
      }
      setSizes(next);
      setLoaded(true);
      return;
    }
    const plans = await Promise.all(
      (["typst", "latex", "both"] as const).map((engine) =>
        call(commands.componentsPlan(componentIdsFor(engine, onboarding.match))),
      ),
    );
    const next: Partial<Record<Engine, number>> = {};
    (["typst", "latex", "both"] as const).forEach((engine, i) => {
      const plan = plans[i];
      if (plan?.ok && plan.data.download_size > 0) next[engine] = plan.data.download_size;
    });
    setSizes(next);
    setLoaded(true);
  });

  const sizeText = (engine: Engine): string | null => {
    const size = sizes()[engine];
    return size ? approxSize(size) : null;
  };

  const typstSize = () => sizeText("typst") ?? TYPST_SIZE_FALLBACK;

  const options = (): RadioOption<Engine>[] => [
    {
      value: "typst",
      title: "Typst",
      badge: (
        <Pill tone="accent-solid" shape="pill">
          {t("shell.onboarding.engine.recommended")}
        </Pill>
      ),
      description: "Modern and fast. Your PDF updates while you type. Easy to learn.",
      extra: sizeLine(`${typstSize()} · installs in under a minute`, "muted"),
    },
    {
      value: "latex",
      title: "LaTeX",
      description:
        "The long-time standard. Pick this if your university or supervisor gives you a LaTeX template, or you already use Overleaf.",
      extra: sizeText("latex")
        ? sizeLine(`${sizeText("latex")} · grows a little as your documents need packages · about two minutes`, "muted")
        : undefined,
    },
    {
      value: "both",
      title: "Both",
      description: "Typst for new work, LaTeX for templates from your university or Overleaf.",
      extra: sizeText("both") ? sizeLine(`${sizeText("both")} · about two minutes`, "faint") : undefined,
    },
  ];

  const submit = () => {
    if (!isFixture()) {
      void saveOnboarding({ engine: onboarding.engine });
      void startInstall(componentIdsFor(onboarding.engine, onboarding.match));
    }
    props.next();
  };

  return (
    <StepLayout
      mark={40}
      title={t("shell.onboarding.engine.title")}
      subtitle="Your thesis is written as plain text and turned into a beautiful PDF. Pick the tool that does the turning — you can add the other one anytime in Settings."
      primary={{ label: "Continue", onClick: submit }}
    >
      <RadioGroup
        variant="card"
        label={t("shell.onboarding.engine.label")}
        options={options()}
        value={onboarding.engine}
        onChange={(engine) => setOnboarding("engine", engine)}
        class={s.cards}
      />
    </StepLayout>
  );
}
