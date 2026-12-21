/**
 * Help › Typst Basics / LaTeX Basics (13C/13D): the same sheet chrome as the
 * Keyboard Shortcuts sheet, a two-column quick reference and a docs link.
 * The snippets follow Typst 0.15 and LaTeX2e syntax.
 */
import { For, createSignal } from "solid-js";
import { Button } from "~/components/Button";
import { Eyebrow } from "~/components/Eyebrow";
import { Sheet } from "~/components/Sheet";
import { t } from "~/i18n";
import { openExternal } from "~/features/preview/platform";
import s from "./Basics.module.css";

export const TYPST_DOCS_URL = "https://typst.app/docs/";
export const LATEX_DOCS_URL = "https://learnlatex.org/";

type Token = { text: string; tone?: "kw" | "str" | "label" | "ref" | "muted" | "bold" };
type Row = { want: string; tokens: Token[] };

const plain = (text: string): Token => ({ text });
const kw = (text: string): Token => ({ text, tone: "kw" });
const str = (text: string): Token => ({ text, tone: "str" });
const label = (text: string): Token => ({ text, tone: "label" });
const ref = (text: string): Token => ({ text, tone: "ref" });
const muted = (text: string): Token => ({ text, tone: "muted" });
const bold = (text: string): Token => ({ text, tone: "bold" });

/** 13C rows, exactly as the approved board. */
export const TYPST_ROWS: readonly Row[] = [
  { want: "about.help.row.heading", tokens: [bold("= Introduction"), plain("     "), bold("== Related work")] },
  { want: "about.help.row.emphasis", tokens: [plain("*important*"), plain("     "), plain("_a term_")] },
  { want: "about.help.row.list", tokens: [plain("- a point"), plain("       "), plain("+ first step")] },
  { want: "about.help.row.cite", tokens: [ref("@hoffmann2024"), plain("     "), ref("@hoffmann2024"), plain("[p. 4]")] },
  {
    want: "about.help.row.figure",
    tokens: [kw("#figure"), plain("("), kw("image"), plain("("), str('"plot.png"'), plain("), caption: [Results])")],
  },
  {
    want: "about.help.row.table",
    tokens: [kw("#table"), plain("(columns: "), str("2"), plain(", [Model], [F1], [RAG], ["), str("0.81"), plain("])")],
  },
  { want: "about.help.row.mathInline", tokens: [plain("$x^2 + y^2$")] },
  {
    want: "about.help.row.mathBlock",
    tokens: [plain("$ sum_(i=1)^n x_i $"), plain("     "), muted("about.help.spacesInside")],
  },
  { want: "about.help.row.footnote", tokens: [kw("#footnote"), plain("[Seen in early 2024.]")] },
  {
    want: "about.help.row.reference",
    tokens: [bold("= Method"), plain(" "), label("<method>"), plain("     see "), ref("@method")],
  },
  { want: "about.help.row.newPage", tokens: [kw("#pagebreak"), plain("()")] },
];

/** 13D rows, exactly as the approved board. */
export const LATEX_ROWS: readonly Row[] = [
  {
    want: "about.help.row.heading",
    tokens: [
      kw("\\chapter"),
      plain("{"),
      bold("Introduction"),
      plain("}   "),
      kw("\\section"),
      plain("{"),
      bold("Related work"),
      plain("}"),
    ],
  },
  {
    want: "about.help.row.emphasis",
    tokens: [kw("\\textbf"), plain("{important}   "), kw("\\emph"), plain("{a term}")],
  },
  {
    want: "about.help.row.list",
    tokens: [kw("\\item"), plain(" a point   "), muted("about.help.insideList")],
  },
  {
    want: "about.help.row.cite",
    tokens: [kw("\\cite"), plain("{"), ref("hoffmann2024"), plain("}   "), kw("\\cite"), plain("[p.~4]{"), ref("hoffmann2024"), plain("}")],
  },
  {
    want: "about.help.row.figure",
    tokens: [kw("\\includegraphics"), plain("{plot}  "), kw("\\caption"), plain("{Results}")],
  },
  {
    want: "about.help.row.table",
    tokens: [kw("\\begin"), plain("{tabular}{ll} Model & F1 \\\\ RAG & "), str("0.81")],
  },
  { want: "about.help.row.mathInline", tokens: [plain("$x^2 + y^2$")] },
  { want: "about.help.row.mathBlock", tokens: [plain("\\[ "), kw("\\sum"), plain("_{i=1}^n x_i \\]")] },
  { want: "about.help.row.footnote", tokens: [kw("\\footnote"), plain("{Seen in early 2024.}")] },
  {
    want: "about.help.row.reference",
    tokens: [kw("\\label"), plain("{"), label("sec:method"), plain("}   see "), kw("\\ref"), plain("{"), ref("sec:method"), plain("}")],
  },
  { want: "about.help.row.newPage", tokens: [kw("\\newpage")] },
];

const [typstOpen, setTypstOpen] = createSignal(false);
const [latexOpen, setLatexOpen] = createSignal(false);

export function openTypstBasics() {
  setTypstOpen(true);
}

export function closeTypstBasics() {
  setTypstOpen(false);
}

export function openLatexBasics() {
  setLatexOpen(true);
}

export function closeLatexBasics() {
  setLatexOpen(false);
}

function toneClass(tone: Token["tone"]): string | undefined {
  return tone ? s[tone] : undefined;
}

function Code(props: { tokens: readonly Token[] }) {
  return (
    <code class={s.code}>
      <For each={props.tokens}>
        {(token) => (
          <span class={toneClass(token.tone)}>
            {token.text.startsWith("about.") ? t(token.text as Parameters<typeof t>[0]) : token.text}
          </span>
        )}
      </For>
    </code>
  );
}

function Basics(props: { open: boolean; close: () => void; title: string; rows: readonly Row[]; doc: string; docLabel: string; docHint: string }) {
  return (
    <Sheet open={props.open} onClose={props.close} width={680} top="48px" labelledBy="basics-title" closeOnScrim>
      <div class={s.body}>
        <header class={s.header}>
          <Eyebrow variant="sheet" class={s.eyebrow}>
            {t("about.help.eyebrow")}
          </Eyebrow>
          <h2 id="basics-title" class={s.title}>
            {props.title}
          </h2>
          <p class={s.subtitle}>{t("about.help.subtitle")}</p>
        </header>
        <div class={s.table}>
          <div class={s.head}>
            <span class={s.want}>{t("about.help.youWant")}</span>
            <span class={s.type}>{t("about.help.youType")}</span>
          </div>
          <For each={props.rows}>
            {(row) => (
              <div class={s.row}>
                <span class={s.want}>{t(row.want as Parameters<typeof t>[0])}</span>
                <div class={s.type}>
                  <Code tokens={row.tokens} />
                </div>
              </div>
            )}
          </For>
        </div>
        <footer class={s.footer}>
          <div class={s.docRow}>
            <button type="button" class={s.doc} onClick={() => void openExternal(props.doc)}>
              {props.docLabel}
            </button>
            <span class={s.hint}>{props.docHint}</span>
          </div>
          <Button variant="primary" size={30} onClick={props.close}>
            {t("common.done")}
          </Button>
        </footer>
      </div>
    </Sheet>
  );
}

export function TypstBasicsSheet() {
  return (
    <Basics
      open={typstOpen()}
      close={() => setTypstOpen(false)}
      title={t("about.help.typstTitle")}
      rows={TYPST_ROWS}
      doc={TYPST_DOCS_URL}
      docLabel={t("about.help.typstDoc")}
      docHint={t("about.help.typstDocHint")}
    />
  );
}

export function LatexBasicsSheet() {
  return (
    <Basics
      open={latexOpen()}
      close={() => setLatexOpen(false)}
      title={t("about.help.latexTitle")}
      rows={LATEX_ROWS}
      doc={LATEX_DOCS_URL}
      docLabel={t("about.help.latexDoc")}
      docHint={t("about.help.latexDocHint")}
    />
  );
}

