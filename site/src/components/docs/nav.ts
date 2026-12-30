/** Docs navigation and page helpers (group order and labels match board a2V6U). */
import { product } from "~/data/product";

export type DocsNavItem = { slug: string; title: string };
export type DocsNavGroup = { label: string; items: DocsNavItem[] };

/** Sidebar groups and order. Every docs/user page (except index.md) must appear once. */
export const docsNav: DocsNavGroup[] = [
  {
    label: "Get started",
    items: [
      { slug: "getting-started", title: "Getting started" },
      { slug: "new-project", title: "Creating a project" },
      { slug: "keyboard-shortcuts", title: "Your own shortcuts" },
      { slug: "settings", title: "Settings" },
      { slug: "templates", title: "Templates" },
      { slug: "faq", title: "FAQ" },
    ],
  },
  {
    label: "Writing",
    items: [
      { slug: "typst-basics", title: "Typst basics" },
      { slug: "latex-basics", title: "LaTeX basics" },
      { slug: "citations", title: "Citations" },
      { slug: "blocks", title: "Reusable blocks" },
    ],
  },
  {
    label: "Research",
    items: [
      { slug: "library-and-reader", title: "Library and reader" },
      { slug: "notes-and-highlights", title: "Notes and highlights" },
      { slug: "zotero", title: "Importing from Zotero" },
      { slug: "browser", title: "Save papers from your browser" },
    ],
  },
  {
    label: "Share and submit",
    items: [
      { slug: "overleaf", title: "Overleaf import and export" },
      { slug: "github-backup", title: "GitHub backup explained" },
      { slug: "exporting", title: "Exporting for submission" },
    ],
  },
  {
    label: "Help",
    items: [
      { slug: "troubleshooting", title: "Troubleshooting" },
      { slug: "linux-keyring", title: "Keyring on Linux" },
      { slug: "report-a-bug", title: "Report a bug" },
    ],
  },
];

export type ExtraCard = { eyebrow: string; label: string; slug: string };

/** Curated second card on Getting started ("Moving from Overleaf?"). */
export const docsExtraCards: Record<string, ExtraCard[]> = {
  "getting-started": [{ eyebrow: "Moving from Overleaf?", label: "Import a project →", slug: "overleaf" }],
};

export function allDocs(): DocsNavItem[] {
  return docsNav.flatMap((group) => group.items);
}

export function groupFor(slug: string): DocsNavGroup | undefined {
  return docsNav.find((group) => group.items.some((item) => item.slug === slug));
}

export function itemFor(slug: string): DocsNavItem | undefined {
  return allDocs().find((item) => item.slug === slug);
}

/** Design footer for Getting started points straight to Typst basics. */
const nextOverrides: Record<string, string> = { "getting-started": "typst-basics" };

export function neighbors(slug: string): { prev?: DocsNavItem; next?: DocsNavItem } {
  const items = allDocs();
  const index = items.findIndex((item) => item.slug === slug);
  if (index < 0) return {};
  const override = nextOverrides[slug];
  const next = override ? items.find((item) => item.slug === override) : items[index + 1];
  return { prev: items[index - 1], next };
}

export function extraCardsFor(slug: string): ExtraCard[] {
  return docsExtraCards[slug] ?? [];
}

/** The GitHub edit link for a docs page. */
export function editUrl(slug: string): string {
  return `${product.repoUrl}/edit/main/docs/user/${slug}.md`;
}

/** "Was this page helpful?" → new GitHub discussion, prefilled. No tracking, no storage. */
export function feedbackUrl(pageTitle: string, slug: string, helpful: "Yes" | "No"): string {
  const page = `https://edtechstack.github.io/paper-writer/docs/${slug}/`;
  const title = `Docs feedback: ${pageTitle}`;
  const body = [
    `Page: ${page}`,
    `Was this page helpful? ${helpful}`,
    "",
    "What could be better?",
    "",
  ].join("\n");
  const query = new URLSearchParams({ category: "general", title, body });
  return `${product.discussionsUrl}/new?${query.toString()}`;
}
