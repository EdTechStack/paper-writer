/** Copy and structure for the four feature tiles and their glass sheets (boards a2VCU, a2VDX–a2VJ2). */
import { product } from "~/data/product";

export type TileId = "research" | "notes" | "writing" | "history";

export type Callout = {
  title: string;
  body: string;
};

export type TileContent = {
  id: TileId;
  title: string;
  line: string;
  /** Text colour over the photo: dark ink on the light photos, white on the blue Writing photo. */
  ink: "dark" | "light";
  background: string;
  sheetLine: string;
  windowAlt: string;
  callouts: readonly [Callout, Callout, Callout];
};

export const TILES: readonly TileContent[] = [
  {
    id: "research",
    title: "Research",
    line: "Your whole library. Read, highlight, cite.",
    ink: "dark",
    background: "#CFDCCB",
    sheetLine: "Every paper. One library.",
    windowAlt:
      "Paper Writer library window: a list of papers on the left, and the selected paper's highlights and cite key on the right.",
    callouts: [
      {
        title: "Search inside highlights",
        body: "Find the sentence you marked, not just the title.",
      },
      {
        title: "Cited in, at a glance",
        body: "See which chapters already use a paper.",
      },
      {
        title: "Cite keys that stay put",
        body: "Imported from Zotero, exactly as they were.",
      },
    ],
  },
  {
    id: "notes",
    title: "Notes",
    line: "Thoughts in the margin, right where you need them.",
    ink: "dark",
    background: "#F6EBC2",
    sheetLine: "Notes that remember where they came from.",
    windowAlt:
      "Paper Writer reader window with a paper in the centre, margin notes beside the text and highlight tools along the top.",
    callouts: [
      {
        title: "Margin notes, lined up",
        body: "Each note sits next to the sentence it is about.",
      },
      {
        title: "Four colours, one key each",
        body: "Press 1 to 4 to highlight. N adds a note.",
      },
      {
        title: "Quote into your chapter",
        body: "Send a highlight to your text, citation included.",
      },
    ],
  },
  {
    id: "writing",
    title: "Writing",
    line: "Typst or LaTeX. The page updates as you type.",
    ink: "light",
    background: "#1F3F86",
    sheetLine: "Write. Cite. See the page.",
    windowAlt:
      "Paper Writer writing window with chapter source on the left and the compiled thesis page on the right.",
    callouts: [
      {
        title: `Compiled in ${product.compileMs} ms`,
        body: "The page updates while you type.",
      },
      {
        title: "Cite with @",
        body: "Your library suggests the paper as you type.",
      },
      {
        title: "The page follows your cursor",
        body: "A bar on the preview shows where you are.",
      },
    ],
  },
  {
    id: "history",
    title: "History",
    line: "Every version kept. Backed up to GitHub.",
    ink: "dark",
    background: "#EECDBA",
    sheetLine: "Every version, side by side.",
    windowAlt:
      "Paper Writer history window showing named milestones of a thesis and a side-by-side comparison of two versions.",
    callouts: [
      {
        title: "Milestones with ⌘S",
        body: "Name a version you can always go back to.",
      },
      {
        title: "Restore without fear",
        body: "Go back in your writing. Notes and library stay as they are.",
      },
      {
        title: "Backed up to GitHub",
        body: "A private repository, updated as you work.",
      },
    ],
  },
] as const;
