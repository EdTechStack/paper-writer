/**
 * ROADMAP.md → typed stages for the Roadmap page (format: header comment of ROADMAP.md).
 * Strict parser: any line that is not part of the format throws
 * `ROADMAP.md:<line>: <what is wrong>`.
 */
import { marked } from "marked";

export type RoadmapTag = "in progress" | "up next" | "shipped";

export type RoadmapItem = {
  name: string;
  /** Item text, inline Markdown allowed. */
  text: string;
  tag?: RoadmapTag;
  /** Slug for anchors (`#windows`). */
  id: string;
};

export type RoadmapGroup = { name?: string; items: RoadmapItem[] };

export type RoadmapStage = {
  /** Eyebrow, from `## <Stage>`. */
  stage: string;
  /** Big headline, from `title:`. */
  title: string;
  intro: string;
  groups: RoadmapGroup[];
  id: string;
};

export type Roadmap = { intro: string; stages: RoadmapStage[] };

const TAGS: readonly RoadmapTag[] = ["in progress", "up next", "shipped"];
const TITLE_PREFIX = "title:";

function fail(line: number, what: string): never {
  throw new Error(`ROADMAP.md:${line}: ${what}`);
}

/** Anchor slug for a stage or item name ("Your own shortcuts" → "your-own-shortcuts"). */
export function slugify(name: string): string {
  return name
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/ß/g, "ss")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

/** Inline Markdown (links, bold) from an item or intro text. */
export function renderInline(markdown: string): string {
  return marked.parseInline(markdown, { async: false }) as string;
}

function parseHeading(line: string, lineNo: number): { level: number; text: string } {
  const match = /^(#{1,6})\s+(.+)$/.exec(line);
  if (!match) fail(lineNo, "malformed heading (expected `# Title`, `## Stage` or `### Group`)");
  const hashes = match[1]!;
  return { level: hashes.length, text: match[2]!.trim() };
}

function parseItem(line: string, lineNo: number): RoadmapItem {
  if (!line.startsWith("- ")) fail(lineNo, "item must look like `- **Name** — text`");
  const body = line.slice(2);
  if (!body.startsWith("**")) fail(lineNo, "item must start with `- **Name**`");
  const close = body.indexOf("**", 2);
  if (close === -1) fail(lineNo, "item name is missing its closing `**`");
  const name = body.slice(2, close).trim();
  if (!name) fail(lineNo, "item name is empty");

  const after = body.slice(close + 2);
  if (!after.startsWith(" — ")) fail(lineNo, "item needs ` — ` between the name and its text");
  let text = after.slice(3).trim();
  if (!text) fail(lineNo, "item text is empty");

  let tag: RoadmapTag | undefined;
  const trailing = /\s*\[([^[\]]*)\]\s*$/.exec(text);
  if (trailing) {
    const candidate = trailing[1]!.trim();
    if (!(TAGS as readonly string[]).includes(candidate)) {
      fail(lineNo, `unknown tag [${candidate}] (use [in progress], [up next] or [shipped])`);
    }
    tag = candidate as RoadmapTag;
    text = text.slice(0, trailing.index).trim();
    if (!text) fail(lineNo, "item text is empty");
  }

  const id = slugify(name);
  if (!id) fail(lineNo, "item name needs letters or numbers for its anchor");

  return tag ? { name, text, tag, id } : { name, text, id };
}

export function parseRoadmap(markdown: string): Roadmap {
  const lines = markdown.replace(/^\uFEFF/, "").split(/\r?\n/);
  const introParagraphs: string[] = [];
  const stages: RoadmapStage[] = [];

  const state = { phase: "top" as "top" | "title" | "intro" | "items" };
  const phase = () => state.phase;
  let paragraph: string[] = [];
  let stage: RoadmapStage | null = null;
  let stageLine = 0;
  let group: RoadmapGroup | null = null;
  let groupLine = 0;
  let seenH1 = false;
  // Stage and item anchors share one page, so every id must be unique.
  const usedIds = new Map<string, number>();
  const claimId = (id: string, lineNo: number) => {
    const first = usedIds.get(id);
    if (first !== undefined) fail(lineNo, `duplicate anchor "${id}" (already used on line ${first}); rename one of them`);
    usedIds.set(id, lineNo);
  };

  const flushTopParagraph = () => {
    if (!paragraph.length) return;
    introParagraphs.push(paragraph.join(" "));
    paragraph = [];
  };

  const finishIntro = () => {
    stage!.intro = paragraph.join(" ");
    paragraph = [];
    state.phase = "items";
  };

  const leaveGroup = () => {
    if (group && group.name !== undefined && group.items.length === 0) {
      fail(groupLine, `group "${group.name}" has no items`);
    }
    group = null;
  };

  const startStage = (name: string, lineNo: number) => {
    const id = slugify(name);
    if (!id) fail(lineNo, "stage name needs letters or numbers for its anchor");
    claimId(id, lineNo);
    stage = { stage: name, title: "", intro: "", groups: [], id };
    stages.push(stage);
    stageLine = lineNo;
    state.phase = "title";
    paragraph = [];
    group = null;
  };

  const handleBlank = () => {
    if (phase() === "top") flushTopParagraph();
    else if (phase() === "intro" && paragraph.length) finishIntro();
  };

  for (let idx = 0; idx < lines.length; idx++) {
    const lineNo = idx + 1;
    const line = lines[idx]!.trim();

    if (line.startsWith("<!--")) {
      let end = idx;
      while (end < lines.length && !lines[end]!.includes("-->")) end++;
      if (end >= lines.length) fail(lineNo, "unclosed HTML comment");
      idx = end;
      handleBlank();
      continue;
    }

    if (line === "") {
      handleBlank();
      continue;
    }

    if (line.startsWith("#")) {
      const heading = parseHeading(line, lineNo);
      if (heading.level === 1) {
        if (phase() !== "top") fail(lineNo, "a `# Title` heading is only allowed before the first `## Stage`");
        if (seenH1) fail(lineNo, "only one `# Title` heading is allowed");
        flushTopParagraph();
        seenH1 = true;
        continue;
      }
      if (heading.level === 2) {
        if (phase() === "title") fail(lineNo, "stage needs a `title:` line before the next `## Stage`");
        if (phase() === "intro") {
          if (!paragraph.length) fail(lineNo, "stage needs an intro paragraph before the next `## Stage`");
          finishIntro();
        }
        if (phase() === "top") flushTopParagraph();
        else leaveGroup();
        startStage(heading.text, lineNo);
        continue;
      }
      if (heading.level === 3) {
        if (phase() === "top") fail(lineNo, "group heading is outside a stage");
        if (phase() === "title") fail(lineNo, "stage needs a `title:` line before a group");
        if (phase() === "intro") {
          if (!paragraph.length) fail(lineNo, "stage needs an intro paragraph before a group");
          finishIntro();
        }
        leaveGroup();
        group = { name: heading.text, items: [] };
        stage!.groups.push(group);
        groupLine = lineNo;
        continue;
      }
      fail(lineNo, "unexpected heading level (use `# Title`, `## Stage` or `### Group`)");
    }

    if (line.startsWith(TITLE_PREFIX)) {
      if (phase() === "top") fail(lineNo, "`title:` line is outside a stage");
      if (phase() !== "title") fail(lineNo, "unexpected `title:` line");
      const value = line.slice(TITLE_PREFIX.length).trim();
      if (!value) fail(lineNo, "stage title is empty");
      stage!.title = value;
      state.phase = "intro";
      continue;
    }

    if (line === "-" || line.startsWith("- ")) {
      if (phase() === "top") fail(lineNo, "item is outside a stage");
      if (phase() === "title") fail(lineNo, "stage needs a `title:` line before items");
      if (phase() === "intro") {
        if (!paragraph.length) fail(lineNo, "stage needs an intro paragraph before items");
        finishIntro();
      }
      const item = parseItem(line, lineNo);
      claimId(item.id, lineNo);
      if (!group) {
        group = { items: [] };
        stage!.groups.push(group);
      }
      group.items.push(item);
      continue;
    }

    if (phase() === "top" || phase() === "intro") {
      paragraph.push(line);
      continue;
    }
    if (phase() === "title") fail(lineNo, "expected a `title:` line right after the `## Stage` heading");
    fail(lineNo, "unexpected text (expected `- **Name** — text`, `### Group` or `## Stage`)");
  }

  if (phase() === "top") fail(1, "no `## Stage` sections found");
  if (phase() === "title") fail(stageLine, `stage "${stage!.stage}" has no \`title:\` line`);
  if (phase() === "intro") {
    if (!paragraph.length) fail(stageLine, `stage "${stage!.stage}" has no intro paragraph`);
    finishIntro();
  }
  leaveGroup();

  return { intro: introParagraphs.join("\n\n"), stages };
}
