import { describe, expect, it } from "vitest";
import type { PlatformState } from "~/data/platforms";
import { platforms } from "~/data/platforms";
import { badgeFor, badges, glyphFill, platformCell, platformCells } from "./platform";

describe("platform cell mapping (state → label/dot)", () => {
  it.each([
    ["available", "Available now", "ready", "#1E8E3E", "#1D1D1F"],
    ["in-progress", "In progress", "building", "#0071E3", "#C7C7CC"],
    ["planned", "Up next", "next", "#86868B", "#C7C7CC"],
  ] as const)("%s renders %s with tone %s and dot %s", (state, label, tone, dot, glyph) => {
    const badge = badgeFor(state as PlatformState);
    expect(badge).toEqual({ label, tone, dot });
    expect(glyphFill[state as PlatformState]).toBe(glyph);
    expect(platformCell({ ...platforms.mac, state: state as PlatformState, id: "mac" })).toMatchObject({
      badgeLabel: label,
      tone,
      dot,
      glyph,
    });
  });

  it("covers every declared state", () => {
    expect(Object.keys(badges).sort()).toEqual(["available", "in-progress", "planned"]);
  });

  it("orders the real platform data Mac, Windows, Linux", () => {
    expect(platformCells.map((c) => c.id)).toEqual(["mac", "windows", "linux"]);
    for (const cell of platformCells) {
      expect(cell.badgeLabel).toBe(badges[cell.state].label);
      expect(cell.dot).toBe(badges[cell.state].dot);
      expect(cell.glyph).toBe(glyphFill[cell.state]);
    }
    expect(platformCells[0]).toMatchObject({ id: "mac", badgeLabel: "Available now", dot: "#1E8E3E" });
  });
});
