/** 18G What is it about? — working title, language, dates and page limit. */
import { createSignal, For, Show } from "solid-js";
import { Checkbox, Popover } from "~/components";
import { RestoreArrow } from "~/design/icons";
import { t } from "~/i18n";
import { bootstrap } from "~/shell/stores";
import { DatePicker } from "~/features/frontmatter/DatePicker";
import { weeksUntil, type LanguageCode } from "../model";
import {
  flowAnswers,
  flowCaps,
  flowTitleError,
  setFlowAbstractGerman,
  setFlowDue,
  setFlowLanguage,
  setFlowPageLimit,
  setFlowTitle,
} from "../store";
import s from "./steps.module.css";

const MONTHS_FULL = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
];

/** "2027-02-14" → "14 February 2027" (board 18G). */
function fullDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  const day = Number(m[3]);
  const month = MONTHS_FULL[Number(m[2]) - 1] ?? m[2];
  return `${day} ${month} ${m[1]}`;
}

function todayIso(): string {
  const frozen = bootstrap()?.frozen_now;
  if (frozen) return frozen.slice(0, 10);
  return new Date().toISOString().slice(0, 10);
}

export function AboutStep() {
  const a = () => flowAnswers()!;
  const caps = () => flowCaps();
  const [dateOpen, setDateOpen] = createSignal(false);
  let dueBtn: HTMLButtonElement | undefined;

  const showAbstract = () => !!caps()?.abstracts && a().language === "en";
  const due = () => a().due;
  const weeks = () => (due() ? weeksUntil(due(), new Date(bootstrap()?.frozen_now ?? Date.now())) : null);
  const dueHelper = () => {
    if (!due()) return t("newProject.about.dueHelper");
    const w = weeks();
    return w != null && w >= 0
      ? t("newProject.about.dueWeeks", { weeks: w })
      : t("newProject.about.dueHelper");
  };

  const languages: Array<{ id: LanguageCode; name: string; sub: string }> = [
    { id: "en", name: t("newProject.about.english"), sub: t("newProject.about.englishSub") },
    { id: "de", name: t("newProject.about.german"), sub: t("newProject.about.germanSub") },
  ];

  const langKeys = (e: KeyboardEvent) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight" && e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    const next: LanguageCode = a().language === "en" ? "de" : "en";
    setFlowLanguage(next);
    queueMicrotask(() => {
      (e.currentTarget as HTMLElement)?.querySelector<HTMLElement>(`[data-lang="${next}"]`)?.focus();
    });
  };

  return (
    <>
      <div class={s.titleField}>
        <label class={s.label} for="np-title-input">
          {t("newProject.about.workingTitle")}
        </label>
        <input
          id="np-title-input"
          class={s.titleInput}
          value={a().title}
          placeholder={t("newProject.about.titlePlaceholder")}
          spellcheck={false}
          autocomplete="off"
          data-autofocus
          aria-invalid={!!flowTitleError() || undefined}
          aria-describedby={flowTitleError() ? "np-title-error" : undefined}
          onInput={(e) => setFlowTitle(e.currentTarget.value)}
        />
        <Show when={flowTitleError()}>
          <div id="np-title-error" class={s.fieldError} role="alert">
            {flowTitleError()}
          </div>
        </Show>
      </div>

      <div class={s.langBlock}>
        <div class={`${s.label} ${s.blockLabel}`}>{t("newProject.about.mainLanguage")}</div>
        <div class={s.langRow} role="radiogroup" aria-label={t("newProject.about.mainLanguage")} onKeyDown={langKeys}>
          <For each={languages}>
            {(lang) => {
              const on = () => a().language === lang.id;
              return (
                <button
                  type="button"
                  role="radio"
                  aria-checked={on()}
                  tabIndex={on() ? 0 : -1}
                  data-lang={lang.id}
                  class={s.langCard}
                  classList={{ [s.langSelected!]: on() }}
                  onClick={() => setFlowLanguage(lang.id)}
                >
                  <span class={`${s.radio18} ${on() ? s.radioOn : ""}`} aria-hidden="true" />
                  <span class={s.langText}>
                    <span class={s.langName}>{lang.name}</span>
                    <span class={s.langSub}>{lang.sub}</span>
                  </span>
                </button>
              );
            }}
          </For>
        </div>
      </div>

      <Show when={showAbstract()}>
        <div class={s.abstractRow}>
          <Checkbox checked={a().abstractGerman} onChange={(on) => setFlowAbstractGerman(on)}>
            {t("newProject.about.abstractGerman")}
          </Checkbox>
          <span class={s.abstractHelper}>{t("newProject.about.abstractGermanSub")}</span>
        </div>
      </Show>

      <div class={s.datesRow}>
        <div class={s.smallField}>
          <label class={s.label} for="np-due-button">
            {t("newProject.about.dueDate")}
          </label>
          <button
            id="np-due-button"
            ref={(el) => (dueBtn = el)}
            type="button"
            class={s.inputBox}
            classList={{ [s.inputBoxEmpty!]: !due() }}
            aria-haspopup="dialog"
            aria-expanded={dateOpen()}
            onClick={() => setDateOpen((v) => !v)}
          >
            {due() ? fullDate(due()) : t("newProject.about.chooseDate")}
          </button>
          <div class={s.helper}>{dueHelper()}</div>
          <Popover
            open={dateOpen()}
            onClose={() => setDateOpen(false)}
            anchor={() => dueBtn ?? null}
            placement="bottom-start"
            material="plain"
            width={252}
            label={t("newProject.about.dueDate")}
          >
            <div class={s.datePop}>
              <DatePicker
                value={due()}
                today={todayIso()}
                onPick={(iso) => {
                  setFlowDue(iso);
                  setDateOpen(false);
                }}
              />
              <Show when={due()}>
                <button
                  type="button"
                  class={s.dateClear}
                  onClick={() => {
                    setFlowDue("");
                    setDateOpen(false);
                  }}
                >
                  {t("newProject.about.noDue")}
                </button>
              </Show>
            </div>
          </Popover>
        </div>
        <div class={s.smallField}>
          <label class={s.label} for="np-page-limit">
            {t("newProject.about.pageLimit")}
            <span class={s.optional}>{t("newProject.about.optional")}</span>
          </label>
          <input
            id="np-page-limit"
            class={s.fieldInput}
            type="number"
            min="1"
            max="9999"
            step="1"
            inputmode="numeric"
            placeholder={t("newProject.about.pageLimitNone")}
            value={a().pageLimit ?? ""}
            onInput={(e) => {
              const field = e.currentTarget;
              const n = Number(field.value);
              if (n === 0) setFlowPageLimit(null); // empty, or 0 = no limit
              else if (Number.isInteger(n) && n > 0 && n <= 9999) setFlowPageLimit(n);
              // The field never shows a number that would not be used.
              const used = String(a().pageLimit ?? "");
              if (field.value !== used) field.value = used;
            }}
          />
          <div class={s.helper}>{t("newProject.about.pageLimitHelper")}</div>
        </div>
      </div>

      <div class={`${s.changeLater} ${s.changeLaterSpaced}`}>
        <RestoreArrow size={14} color="var(--c-text-3)" />
        <span>{t("newProject.about.changeLater")}</span>
      </div>
    </>
  );
}
