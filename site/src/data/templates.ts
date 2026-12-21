/**
 * Names in the hero's templates strip (board: Templates strip). Only what the app ships:
 * `source` says where it is (template folder, citation style, or engine). Face values are
 * the designed ones from templates.jsx.
 */
export type TemplateName = {
  name: string;
  source: string;
  font: "sans" | "serif" | "serif-italic" | "mono";
  size: number;
  weight: number;
  letterSpacing: string;
  lineHeight: number;
};

export const templateNames: TemplateName[] = [
  {
    name: "typst",
    source: "engine:typst",
    font: "sans",
    size: 30,
    weight: 700,
    letterSpacing: "-0.04em",
    lineHeight: 36,
  },
  {
    name: "ACL",
    source: "template:acl-paper",
    font: "serif",
    size: 36,
    weight: 700,
    letterSpacing: "0.04em",
    lineHeight: 44,
  },
  {
    name: "APA 7th",
    source: "csl:apa",
    font: "sans",
    size: 30,
    weight: 700,
    letterSpacing: "-0.03em",
    lineHeight: 36,
  },
  {
    name: "Chicago",
    source: "csl:chicago-author-date",
    font: "serif-italic",
    size: 36,
    weight: 400,
    letterSpacing: "-0.01em",
    lineHeight: 44,
  },
  {
    name: "Universität Münster",
    source: "template:uni-ms-thesis",
    font: "sans",
    size: 27,
    weight: 600,
    letterSpacing: "-0.02em",
    lineHeight: 34,
  },
  {
    name: "IEEE",
    source: "csl:ieee",
    font: "sans",
    size: 28,
    weight: 860,
    letterSpacing: "0.06em",
    lineHeight: 34,
  },
  {
    name: "MLA",
    source: "csl:mla",
    font: "sans",
    size: 26,
    weight: 900,
    letterSpacing: "0.04em",
    lineHeight: 32,
  },
  {
    name: "Vancouver",
    source: "csl:vancouver",
    font: "sans",
    size: 29,
    weight: 300,
    letterSpacing: "-0.02em",
    lineHeight: 36,
  },
  {
    name: "LaTeX",
    source: "engine:latex",
    font: "serif",
    size: 32,
    weight: 400,
    letterSpacing: "normal",
    lineHeight: 40,
  },
];
