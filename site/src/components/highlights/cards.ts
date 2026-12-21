/**
 * Copy and geometry for the seven highlight cards (board a2X9T + hl*.jsx).
 * Values are the Paper JSX inline styles; images live in ~/assets/highlights.
 */
export interface Crop {
  left: number;
  top: number;
  width: number;
  height: number;
  /** Border radius per corner, as in the JSX (only the top corners are rounded). */
  radius: string;
}

export interface HighlightCard {
  id: string;
  eyebrow: string;
  /** Two lines, separated by a <br /> as on the board. */
  lines: [string, string];
  image: string;
  alt: string;
  crop: Crop;
  /** Card 5's floating Notes window sits in front of the back window. */
  front?: Crop & { image: string; alt: string };
}

export const highlights: HighlightCard[] = [
  {
    id: "library",
    eyebrow: "01 · Library",
    lines: ["Every paper you read, in one place.", "Across every project."],
    image: "hl1-window.webp",
    alt: "Paper Writer's All Papers library listing papers across projects.",
    crop: { left: 100, top: 200, width: 1100, height: 560, radius: "12px 0 0 0" },
  },
  {
    id: "reading",
    eyebrow: "02 · Reading",
    lines: ["Highlight a sentence. Write the note", "right next to it, inside the paper."],
    image: "hl2-window.webp",
    alt: "Reading a paper in Paper Writer with highlights and margin notes beside the text.",
    crop: { left: 0, top: 200, width: 1100, height: 560, radius: "0 12px 0 0" },
  },
  {
    id: "templates",
    eyebrow: "03 · Templates",
    lines: ["Start from your university’s template.", "Title page, margins and citations already set."],
    image: "hl3-window.webp",
    alt: "Template gallery with university thesis templates ready to start from.",
    crop: { left: 100, top: 200, width: 1100, height: 560, radius: "12px 0 0 0" },
  },
  {
    id: "writing",
    eyebrow: "04 · Writing",
    lines: ["Write Typst or LaTeX, directly.", "The printed page updates as you type."],
    image: "hl4-window.webp",
    alt: "Typst source beside the live rendered page in Paper Writer.",
    crop: { left: 48, top: 200, width: 1152, height: 560, radius: "12px 0 0 0" },
  },
  {
    id: "side-by-side",
    eyebrow: "05 · Side by side",
    lines: ["Keep the paper beside your text.", "Or give your notes their own window."],
    image: "hl5-back-window.webp",
    alt: "Paper Writer's writing pane with the rendered paper beside it.",
    crop: { left: 48, top: 200, width: 1152, height: 560, radius: "12px 0 0 0" },
    front: {
      left: 112,
      top: 440,
      width: 500,
      height: 360,
      radius: "12px",
      image: "hl5-front-notes.webp",
      alt: "A separate Notes window showing linked paper highlights.",
    },
  },
  {
    id: "document-settings",
    eyebrow: "06 · Document Settings",
    lines: ["Title page, abstract, list of figures.", "Switch them on. No code required."],
    image: "hl6-window.webp",
    alt: "Document Settings pane with toggles for the title page, abstract and list of figures.",
    crop: { left: 48, top: 200, width: 1152, height: 560, radius: "12px 0 0 0" },
  },
  {
    id: "history",
    eyebrow: "07 · History",
    lines: ["Every version, word by word.", "Backed up to your GitHub."],
    image: "hl7-window.webp",
    alt: "History timeline with milestones backed up to GitHub.",
    crop: { left: 48, top: 200, width: 1104, height: 560, radius: "12px 12px 0 0" },
  },
];
