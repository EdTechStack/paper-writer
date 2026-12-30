import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parseRoadmap } from "~/lib/roadmap";
import {
  cardTag,
  laterStages,
  numberedGroups,
  stageBackground,
  worksCards,
  worksStage,
} from "./page";

const realRoadmap = readFileSync(new URL("../../../../ROADMAP.md", import.meta.url), "utf8");

const fixtureLines = [
  "# Roadmap",
  "",
  "Intro.",
  "",
  "## In the works",
  "title: Coming soon.",
  "Being built right now.",
  "",
  "- **Windows** — Native app. [in progress]",
  "- **Linux** — AppImage. [up next]",
  "- **Polish** — Clean.",
  "- **Extra** — Fourth card.",
  "",
  "## Up next",
  "title: Then Linux.",
  "Next things.",
  "",
  "### Ground rules",
  "- **Shortcuts** — Change keys.",
  "### Writing",
  "- **Quote** — Paste a citation. [in progress]",
  "",
  "## Shipped",
  "title: Already in the app.",
  "Done.",
  "",
  "- **Done thing** — Shipped. [shipped]",
];

describe("roadmap page model", () => {
  it("puts the first stage in cards and every other stage in list sections", () => {
    const roadmap = parseRoadmap(fixtureLines.join("\n"));
    expect(worksStage(roadmap)?.stage).toBe("In the works");
    expect(worksCards(roadmap).map((item) => item.name)).toEqual(["Windows", "Linux", "Polish", "Extra"]);
    expect(worksCards(roadmap).map((item) => item.tag)).toEqual(["in progress", "up next", undefined, undefined]);
    expect(worksCards(roadmap).map((item) => cardTag(item.tag))).toEqual([
      "in progress",
      "up next",
      "none",
      "none",
    ]);
    expect(laterStages(roadmap).map((stage) => stage.stage)).toEqual(["Up next", "Shipped"]);
    expect(laterStages(roadmap).map((stage) => stage.title)).toEqual(["Then Linux.", "Already in the app."]);
  });

  it("numbers list items across groups without restarting", () => {
    const roadmap = parseRoadmap(fixtureLines.join("\n"));
    const upNext = laterStages(roadmap)[0]!;
    const groups = numberedGroups(upNext);
    expect(groups.map((group) => group.name)).toEqual(["Ground rules", "Writing"]);
    expect(groups.flatMap((group) => group.items.map(({ number, item }) => `${number} ${item.name}`))).toEqual([
      "01 Shortcuts",
      "02 Quote",
    ]);
    const shipped = numberedGroups(laterStages(roadmap)[1]!);
    expect(shipped.flatMap((group) => group.items.map(({ number, item }) => `${number} ${item.name}`))).toEqual([
      "01 Done thing",
    ]);
  });

  it("alternates grey and white list section backgrounds", () => {
    expect([0, 1, 2, 3].map(stageBackground)).toEqual(["grey", "white", "grey", "white"]);
  });

  it("moving one item line moves it between the card row and the other stage's list", () => {
    const windowsLine = "- **Windows** — Native app. [in progress]";
    const before = parseRoadmap(fixtureLines.join("\n"));
    expect(worksCards(before).map((item) => item.id)).toEqual(["windows", "linux", "polish", "extra"]);
    expect(numberedGroups(laterStages(before)[1]!).flatMap((g) => g.items.map((i) => i.item.id))).toEqual([
      "done-thing",
    ]);

    const movedLines = fixtureLines.filter((line) => line !== windowsLine);
    movedLines.push(windowsLine);
    const after = parseRoadmap(movedLines.join("\n"));
    expect(worksCards(after).map((item) => item.id)).toEqual(["linux", "polish", "extra"]);
    const shipped = numberedGroups(laterStages(after)[1]!);
    expect(shipped.flatMap((group) => group.items.map((entry) => `${entry.number} ${entry.item.id}`))).toEqual([
      "01 done-thing",
      "02 windows",
    ]);
  });

  it("maps the real ROADMAP.md into its cards and 5 list sections", () => {
    const roadmap = parseRoadmap(realRoadmap);
    const cards = worksCards(roadmap);
    expect(cards.map((item) => item.id)).toEqual([
      "reusable-blocks",
      "finishing-touches",
      "your-own-shortcuts-and-clearer-settings",
    ]);
    expect(cards.every((item) => item.tag === "in progress")).toBe(true);

    const stages = laterStages(roadmap);
    expect(stages).toHaveLength(5);
    expect(stages.map((_, index) => stageBackground(index))).toEqual([
      "grey",
      "white",
      "grey",
      "white",
      "grey",
    ]);
    const totals = stages.map((stage) =>
      numberedGroups(stage).reduce((count, group) => count + group.items.length, 0),
    );
    expect(totals).toEqual([4, 4, 10, 3, 9]);
    for (const stage of stages) {
      const numbers = numberedGroups(stage).flatMap((group) => group.items.map((entry) => entry.number));
      expect(numbers).toEqual(numbers.map((_, index) => String(index + 1).padStart(2, "0")));
    }
  });
});
