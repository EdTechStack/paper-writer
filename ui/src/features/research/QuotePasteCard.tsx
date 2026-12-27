/**
 * "This quote is from a paper in another project" card at the cursor (Issue 11 §4,
 * board 18D side frame). Nothing is inserted until the user chooses: add the paper
 * to this project's library (so the key resolves), paste text only, or Esc.
 */
import { createSignal, Show } from "solid-js";
import { render } from "solid-js/web";
import { Button, Popover, overlayRoot } from "~/components";
import { t } from "~/i18n";
import { crossProjectBody, type CopiedQuote } from "./copiedQuote";
import s from "./QuotePasteCard.module.css";

export type QuoteCardChoice = "add" | "plain" | "cancel";
export type QuoteCardAnchor = { x: number; y: number; width: number; height: number };

type CardState = { anchor: QuoteCardAnchor; source: CopiedQuote };

const [card, setCard] = createSignal<CardState | null>(null);
let answer: ((choice: QuoteCardChoice) => void) | null = null;
let mounted = false;

function choose(choice: QuoteCardChoice) {
  setCard(null);
  const a = answer;
  answer = null;
  a?.(choice);
}

function QuoteCardHost() {
  return (
    <Show when={card()}>
      {(c) => (
        <Popover
          open={!!card()}
          onClose={() => choose("cancel")}
          anchor={() => c().anchor}
          placement="bottom-start"
          material="plain"
          width={460}
          label={t("research.quote.otherProjectTitle")}
        >
          <div class={s.card}>
            <div class={s.title}>{t("research.quote.otherProjectTitle")}</div>
            <div class={s.body}>{crossProjectBody(c().source)}</div>
            <div class={s.actions}>
              <Button variant="primary" onClick={() => choose("add")}>
                {t("research.quote.addToLibrary")}
              </Button>
              <Button variant="secondary" onClick={() => choose("plain")}>
                {t("research.quote.pasteTextOnly")}
              </Button>
            </div>
          </div>
        </Popover>
      )}
    </Show>
  );
}

function mount() {
  if (mounted) return;
  mounted = true;
  const el = document.createElement("div");
  overlayRoot().append(el);
  render(() => <QuoteCardHost />, el);
}

/** Ask what to do with a quote from another project's library. Resolves once. */
export function askAddToLibrary(anchor: QuoteCardAnchor, source: CopiedQuote): Promise<QuoteCardChoice> {
  mount();
  answer?.("cancel");
  setCard({ anchor, source });
  return new Promise((resolve) => (answer = resolve));
}
