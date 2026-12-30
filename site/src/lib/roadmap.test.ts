import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parseRoadmap, renderInline, slugify } from "./roadmap";

const realRoadmap = readFileSync(new URL("../../../ROADMAP.md", import.meta.url), "utf8");

function errorOf(markdown: string): Error {
  try {
    parseRoadmap(markdown);
  } catch (error) {
    return error as Error;
  }
  throw new Error("expected parseRoadmap to throw");
}

describe("parseRoadmap · format rules", () => {
  it("reads the top intro paragraphs, skips the HTML comment and keeps stage order", () => {
    const markdown = [
      "# Roadmap", // 1
      "", // 2
      "First paragraph", // 3
      "wraps here.", // 4
      "", // 5
      "<!--", // 6
      "How to edit (ignored).", // 7
      "-->", // 8
      "", // 9
      "Second [paragraph](https://example.test).", // 10
      "", // 11
      "## Up next", // 12
      "title: Faster every day.", // 13
      "Small things work.", // 14
      "", // 15
      "- **Windows** — A native app. [in progress]", // 16
      "- **Linux** — AppImage and more.", // 17
      "- **History** — Kept. [shipped]", // 18
      "- **Ideas** — Later. [up next]", // 19
    ].join("\n");

    const roadmap = parseRoadmap(markdown);
    expect(roadmap.intro).toBe("First paragraph wraps here.\n\nSecond [paragraph](https://example.test).");
    expect(roadmap.intro).not.toContain("How to edit");
    expect(roadmap.stages).toHaveLength(1);

    const [stage] = roadmap.stages;
    expect(stage).toMatchObject({
      stage: "Up next",
      title: "Faster every day.",
      intro: "Small things work.",
      id: "up-next",
    });
    expect(stage!.groups).toHaveLength(1);
    expect(stage!.groups[0]!.name).toBeUndefined();
    expect(stage!.groups[0]!.items).toEqual([
      { name: "Windows", text: "A native app.", tag: "in progress", id: "windows" },
      { name: "Linux", text: "AppImage and more.", id: "linux" },
      { name: "History", text: "Kept.", tag: "shipped", id: "history" },
      { name: "Ideas", text: "Later.", tag: "up next", id: "ideas" },
    ]);
    expect(stage!.groups[0]!.items[1]).not.toHaveProperty("tag");
  });

  it("supports multiple stages and keeps them in file order", () => {
    const roadmap = parseRoadmap(
      [
        "## In the works",
        "title: Coming soon.",
        "Being built.",
        "",
        "- **Windows** — Native. [in progress]",
        "",
        "## Shipped",
        "title: Already in the app.",
        "Done.",
        "",
        "- **Polish** — Clean.",
      ].join("\n"),
    );
    expect(roadmap.stages.map((stage) => stage.stage)).toEqual(["In the works", "Shipped"]);
    expect(roadmap.stages.map((stage) => stage.id)).toEqual(["in-the-works", "shipped"]);
    expect(roadmap.stages[1]!.groups[0]!.items[0]).toEqual({ name: "Polish", text: "Clean.", id: "polish" });
  });

  it("rejects duplicate anchors across stages and items", () => {
    const twice = [
      "## In the works",
      "title: Coming soon.",
      "Being built.",
      "",
      "- **Windows** — Native. [in progress]",
      "",
      "## Later",
      "title: Someday.",
      "Maybe.",
      "",
      "- **Windows** — Arm build.",
    ].join("\n");
    expect(() => parseRoadmap(twice)).toThrow(/ROADMAP.md:11: duplicate anchor "windows" \(already used on line 5\)/);
    const stageClash = ["## Linux", "title: T.", "Intro.", "", "- **Linux** — Clash."].join("\n");
    expect(() => parseRoadmap(stageClash)).toThrow(/duplicate anchor "linux"/);
  });

  it("parses optional ### groups and keeps items inside their group", () => {
    const roadmap = parseRoadmap(
      [
        "## AI, on your terms",
        "title: Help when you ask for it.",
        "Optional AI.",
        "",
        "### Ground rules",
        "- **A record** — Logged. [up next]",
        "- **You set the dial** — On or off.",
        "",
        "### Writing",
        "- **Tab to complete** — Next words. [in progress]",
      ].join("\n"),
    );
    const [stage] = roadmap.stages;
    expect(stage!.id).toBe("ai-on-your-terms");
    expect(stage!.groups).toEqual([
      {
        name: "Ground rules",
        items: [
          { name: "A record", text: "Logged.", tag: "up next", id: "a-record" },
          { name: "You set the dial", text: "On or off.", id: "you-set-the-dial" },
        ],
      },
      {
        name: "Writing",
        items: [{ name: "Tab to complete", text: "Next words.", tag: "in progress", id: "tab-to-complete" }],
      },
    ]);
  });

  it("starts an unnamed group only when items appear before the first ###", () => {
    const leading = parseRoadmap(
      ["## Stage", "title: T.", "Intro.", "", "- **One** — First.", "### Group", "- **Two** — Second."].join("\n"),
    );
    expect(leading.stages[0]!.groups.map((group) => group.name)).toEqual([undefined, "Group"]);
    expect(leading.stages[0]!.groups[0]!.items.map((item) => item.name)).toEqual(["One"]);
    expect(leading.stages[0]!.groups[1]!.items.map((item) => item.name)).toEqual(["Two"]);

    const grouped = parseRoadmap(
      ["## Stage", "title: T.", "Intro.", "", "### Group", "- **One** — First."].join("\n"),
    );
    expect(grouped.stages[0]!.groups.map((group) => group.name)).toEqual(["Group"]);
  });

  it("joins wrapped lines in a stage intro and ignores comments anywhere", () => {
    const roadmap = parseRoadmap(
      [
        "## Stage",
        "title: T.",
        "An intro that",
        "wraps over lines.",
        "",
        "<!-- stage note -->",
        "- **One** — First.",
      ].join("\n"),
    );
    expect(roadmap.stages[0]!.intro).toBe("An intro that wraps over lines.");
    expect(roadmap.stages[0]!.groups[0]!.items[0]!.name).toBe("One");
  });

  it("accepts CRLF line endings and a BOM", () => {
    const roadmap = parseRoadmap(
      ["# Roadmap", "", "Intro.", "", "## Stage", "title: T.", "Text.", "", "- **One** — First. [shipped]"].join("\r\n"),
    );
    expect(roadmap.intro).toBe("Intro.");
    expect(roadmap.stages[0]!.groups[0]!.items[0]).toEqual({
      name: "One",
      text: "First.",
      tag: "shipped",
      id: "one",
    });
    expect(parseRoadmap(`\uFEFF${["## Stage", "title: T.", "Text."].join("\n")}`).stages[0]!.title).toBe("T.");
  });
});

describe("slugify + renderInline", () => {
  it("slugs names to lowercase anchors", () => {
    expect(slugify("Windows")).toBe("windows");
    expect(slugify("Linux")).toBe("linux");
    expect(slugify("Your own shortcuts")).toBe("your-own-shortcuts");
    expect(slugify("AI, on your terms")).toBe("ai-on-your-terms");
    expect(slugify("  Real-time collaboration  ")).toBe("real-time-collaboration");
    expect(slugify("Über Größe")).toBe("uber-grosse");
  });

  it("renders inline Markdown links and bold", () => {
    expect(renderInline("See [GitHub](https://example.test) and **bold**.")).toBe(
      'See <a href="https://example.test">GitHub</a> and <strong>bold</strong>.',
    );
  });
});

describe("parseRoadmap · real ROADMAP.md", () => {
  it("parses the file at repo root with the expected stages and item counts", () => {
    const roadmap = parseRoadmap(realRoadmap);
    expect(roadmap.intro).not.toContain("How to edit");
    expect(roadmap.intro).toContain("[GitHub Discussions](https://github.com/EdTechStack/paper-writer/discussions)");
    expect(roadmap.stages.map((stage) => stage.stage)).toEqual([
      "In the works",
      "Up next",
      "Exploring",
      "AI, on your terms",
      "Later",
      "Shipped",
    ]);
    expect(roadmap.stages.map((stage) => stage.title)).toEqual([
      "Coming soon.",
      "Faster every day.",
      "Writing, made easier.",
      "Help when you ask for it.",
      "Write together.",
      "Already in the app.",
    ]);
    expect(roadmap.stages.map((stage) => stage.id)).toEqual([
      "in-the-works",
      "up-next",
      "exploring",
      "ai-on-your-terms",
      "later",
      "shipped",
    ]);
    expect(
      roadmap.stages.map((stage) => stage.groups.reduce((count, group) => count + group.items.length, 0)),
    ).toEqual([3, 4, 4, 10, 3, 9]);

    const works = roadmap.stages[0]!;
    expect(works.groups[0]!.items.map((item) => item.name)).toEqual([
      "Reusable blocks",
      "Finishing touches",
      "Your own shortcuts and clearer Settings",
    ]);
    expect(works.groups[0]!.items.map((item) => item.id)).toEqual([
      "reusable-blocks",
      "finishing-touches",
      "your-own-shortcuts-and-clearer-settings",
    ]);
    expect(works.groups[0]!.items.every((item) => item.tag === "in progress")).toBe(true);

    const ai = roadmap.stages[3]!;
    expect(ai.groups.map((group) => group.name)).toEqual(["Ground rules", "Writing", "Reading"]);
    expect(ai.groups.map((group) => group.items.length)).toEqual([4, 4, 2]);

    const later = roadmap.stages[4]!;
    expect(later.groups.map((group) => group.name)).toEqual(["Teamwork", "More places to back up"]);
    expect(later.groups.map((group) => group.items.length)).toEqual([2, 1]);

    const allItems = roadmap.stages.flatMap((stage) => stage.groups.flatMap((group) => group.items));
    expect(new Set(allItems.map((item) => item.id)).size).toBe(allItems.length);
  });

  it("moving one item line moves it to the other stage", () => {
    const windowsLine = "- **Windows** — Native app. [in progress]";
    const lines = [
      "# Roadmap",
      "",
      "Intro.",
      "",
      "## In the works",
      "title: Coming soon.",
      "Being built right now.",
      "",
      windowsLine,
      "- **Linux** — AppImage. [in progress]",
      "",
      "## Shipped",
      "title: Already in the app.",
      "Done.",
      "",
      "- **Polish** — Clean.",
    ];
    const before = parseRoadmap(lines.join("\n"));
    expect(before.stages[0]!.groups[0]!.items.map((item) => item.name)).toEqual(["Windows", "Linux"]);
    expect(before.stages[1]!.groups[0]!.items.map((item) => item.name)).toEqual(["Polish"]);

    const afterLines = lines.filter((line) => line !== windowsLine);
    afterLines.push(windowsLine);
    const after = parseRoadmap(afterLines.join("\n"));
    expect(after.stages[0]!.groups[0]!.items.map((item) => item.name)).toEqual(["Linux"]);
    expect(after.stages[1]!.groups[0]!.items.map((item) => item.name)).toEqual(["Polish", "Windows"]);
    expect(after.stages[1]!.groups[0]!.items[1]!.id).toBe("windows");
  });
});

describe("parseRoadmap · errors with file line numbers", () => {
  const errors: Array<{ name: string; markdown: string; line: number; message: string }> = [
    {
      name: "no stages in an empty file",
      markdown: "",
      line: 1,
      message: "no `## Stage` sections found",
    },
    {
      name: "no stages in an intro-only file",
      markdown: ["# Roadmap", "", "Just intro."].join("\n"),
      line: 1,
      message: "no `## Stage` sections found",
    },
    {
      name: "malformed heading",
      markdown: "##Stage",
      line: 1,
      message: "malformed heading (expected `# Title`, `## Stage` or `### Group`)",
    },
    {
      name: "bare # line is a malformed heading",
      markdown: "#",
      line: 1,
      message: "malformed heading (expected `# Title`, `## Stage` or `### Group`)",
    },
    {
      name: "second # title heading",
      markdown: ["# One", "# Two"].join("\n"),
      line: 2,
      message: "only one `# Title` heading is allowed",
    },
    {
      name: "# heading after a stage",
      markdown: ["## Stage", "title: T.", "Intro.", "", "- **I** — T.", "# Late"].join("\n"),
      line: 6,
      message: "a `# Title` heading is only allowed before the first `## Stage`",
    },
    {
      name: "unexpected heading level",
      markdown: "#### Deep",
      line: 1,
      message: "unexpected heading level (use `# Title`, `## Stage` or `### Group`)",
    },
    {
      name: "title: line outside a stage",
      markdown: ["Intro.", "", "title: Headline."].join("\n"),
      line: 3,
      message: "`title:` line is outside a stage",
    },
    {
      name: "item outside a stage",
      markdown: ["Intro.", "", "- **Item** — Text."].join("\n"),
      line: 3,
      message: "item is outside a stage",
    },
    {
      name: "group heading outside a stage",
      markdown: ["Intro.", "### Group"].join("\n"),
      line: 2,
      message: "group heading is outside a stage",
    },
    {
      name: "missing title line after stage heading",
      markdown: ["## Stage", "Intro text."].join("\n"),
      line: 2,
      message: "expected a `title:` line right after the `## Stage` heading",
    },
    {
      name: "missing title before next stage",
      markdown: ["## One", "", "## Two"].join("\n"),
      line: 3,
      message: "stage needs a `title:` line before the next `## Stage`",
    },
    {
      name: "missing title before a group",
      markdown: ["## One", "### Group"].join("\n"),
      line: 2,
      message: "stage needs a `title:` line before a group",
    },
    {
      name: "missing title before items",
      markdown: ["## One", "- **Item** — Text."].join("\n"),
      line: 2,
      message: "stage needs a `title:` line before items",
    },
    {
      name: "stage ending without a title",
      markdown: "## One",
      line: 1,
      message: 'stage "One" has no `title:` line',
    },
    {
      name: "empty stage title",
      markdown: ["## One", "title:   "].join("\n"),
      line: 2,
      message: "stage title is empty",
    },
    {
      name: "second title: line in a stage",
      markdown: ["## One", "title: T.", "Intro.", "", "title: Again"].join("\n"),
      line: 5,
      message: "unexpected `title:` line",
    },
    {
      name: "title: line in the intro paragraph",
      markdown: ["## One", "title: T.", "title: Again"].join("\n"),
      line: 3,
      message: "unexpected `title:` line",
    },
    {
      name: "missing intro before next stage",
      markdown: ["## One", "title: T.", "", "## Two", "title: T2.", "Intro 2."].join("\n"),
      line: 4,
      message: "stage needs an intro paragraph before the next `## Stage`",
    },
    {
      name: "missing intro before a group",
      markdown: ["## One", "title: T.", "### Group"].join("\n"),
      line: 3,
      message: "stage needs an intro paragraph before a group",
    },
    {
      name: "missing intro before items",
      markdown: ["## One", "title: T.", "- **Item** — Text."].join("\n"),
      line: 3,
      message: "stage needs an intro paragraph before items",
    },
    {
      name: "stage ending without an intro paragraph",
      markdown: ["## One", "title: T."].join("\n"),
      line: 1,
      message: 'stage "One" has no intro paragraph',
    },
    {
      name: "empty group before next stage",
      markdown: ["## One", "title: T.", "Intro.", "", "### Group", "", "## Two", "title: T2.", "Intro 2."].join("\n"),
      line: 5,
      message: 'group "Group" has no items',
    },
    {
      name: "empty group before next group",
      markdown: ["## One", "title: T.", "Intro.", "", "### Group", "### Next", "- **I** — T."].join("\n"),
      line: 5,
      message: 'group "Group" has no items',
    },
    {
      name: "empty group at end of file",
      markdown: ["## One", "title: T.", "Intro.", "", "### Group"].join("\n"),
      line: 5,
      message: 'group "Group" has no items',
    },
    {
      name: "stage name without slug characters",
      markdown: "## 🚀",
      line: 1,
      message: "stage name needs letters or numbers for its anchor",
    },
    {
      name: "unexpected text in the item section",
      markdown: ["## One", "title: T.", "Intro.", "", "Just a paragraph."].join("\n"),
      line: 5,
      message: "unexpected text (expected `- **Name** — text`, `### Group` or `## Stage`)",
    },
    {
      name: "unclosed HTML comment",
      markdown: ["## One", "title: T.", "Intro.", "", "<!-- never closed"].join("\n"),
      line: 5,
      message: "unclosed HTML comment",
    },
    {
      name: "bare dash is not an item",
      markdown: ["## One", "title: T.", "Intro.", "", "-"].join("\n"),
      line: 5,
      message: "item must look like `- **Name** — text`",
    },
    {
      name: "item without bold name",
      markdown: ["## One", "title: T.", "Intro.", "", "- Item — Text."].join("\n"),
      line: 5,
      message: "item must start with `- **Name**`",
    },
    {
      name: "item name missing closing **",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item — Text."].join("\n"),
      line: 5,
      message: "item name is missing its closing `**`",
    },
    {
      name: "empty item name",
      markdown: ["## One", "title: T.", "Intro.", "", "- ** ** — Text."].join("\n"),
      line: 5,
      message: "item name is empty",
    },
    {
      name: "item missing the em dash separator",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item** - Text."].join("\n"),
      line: 5,
      message: "item needs ` — ` between the name and its text",
    },
    {
      name: "item em dash without spaces",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item**—Text."].join("\n"),
      line: 5,
      message: "item needs ` — ` between the name and its text",
    },
    {
      name: "item text empty after its tag",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item** — [in progress]"].join("\n"),
      line: 5,
      message: "item text is empty",
    },
    {
      name: "unknown item tag",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item** — Text. [done]"].join("\n"),
      line: 5,
      message: "unknown tag [done] (use [in progress], [up next] or [shipped])",
    },
    {
      name: "item tag with wrong case",
      markdown: ["## One", "title: T.", "Intro.", "", "- **Item** — Text. [In Progress]"].join("\n"),
      line: 5,
      message: "unknown tag [In Progress] (use [in progress], [up next] or [shipped])",
    },
    {
      name: "item name without slug characters",
      markdown: ["## One", "title: T.", "Intro.", "", "- **!!!** — Text."].join("\n"),
      line: 5,
      message: "item name needs letters or numbers for its anchor",
    },
  ];

  it.each(errors)("$name → line $line", ({ markdown, line, message }) => {
    const error = errorOf(markdown);
    expect(error).toBeInstanceOf(Error);
    expect(error.message).toBe(`ROADMAP.md:${line}: ${message}`);
  });
});
