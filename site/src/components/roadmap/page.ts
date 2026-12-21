/**
 * Roadmap page model: turns parsed ROADMAP.md stages into the pieces the page renders
 * (first stage cards, later list sections, numbering across groups, background alternation).
 */
import type { Roadmap, RoadmapItem, RoadmapStage } from "~/lib/roadmap";

export type NumberedItem = { item: RoadmapItem; number: string };
export type NumberedGroup = { name?: string; items: NumberedItem[] };

/** First stage ("In the works"): rendered as the card row. */
export function worksStage(roadmap: Roadmap): RoadmapStage | undefined {
  return roadmap.stages[0];
}

/** Cards of the first stage, in file order. More than three wrap to a new row in CSS. */
export function worksCards(roadmap: Roadmap): RoadmapItem[] {
  return worksStage(roadmap)?.groups.flatMap((group) => group.items) ?? [];
}

/** Every other stage: rendered as eyebrow + title + intro on the left and a numbered list right. */
export function laterStages(roadmap: Roadmap): RoadmapStage[] {
  return roadmap.stages.slice(1);
}

/** Number items of a stage across its groups: 01, 02, … numbering never restarts at a group. */
export function numberedGroups(stage: RoadmapStage): NumberedGroup[] {
  let count = 0;
  return stage.groups.map((group) => ({
    name: group.name,
    items: group.items.map((item) => ({ item, number: String(++count).padStart(2, "0") })),
  }));
}

/** First list section after the dark CTA is grey, then white, alternating like the design. */
export function stageBackground(index: number): "grey" | "white" {
  return index % 2 === 0 ? "grey" : "white";
}

/** Eyebrow of a card: uppercase in CSS; absent when the item has no tag. */
export function cardTag(tag: RoadmapItem["tag"]): string {
  return tag ?? "none";
}
