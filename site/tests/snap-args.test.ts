import { describe, expect, it } from "vitest";
import { parseSnapArgs, snapName, snapSuffix } from "../scripts/snap-args.mjs";

describe("snap argument parser", () => {
  it("parses sections and pages with defaults", () => {
    const { options, targets } = parseSnapArgs(["hero", "page:/roadmap/"], {});
    expect(options).toEqual({ width: 1440, height: 900, scale: 1, full: false, viewport: false });
    expect(targets.map((t) => [t.kind, t.path, t.section])).toEqual([
      ["section", "/", "hero"],
      ["page", "/roadmap/", null],
    ]);
  });

  it("keeps page query and hash in the path", () => {
    const { targets } = parseSnapArgs(["page:/?card=3", "page:/docs/?x=1#top"], {});
    expect(targets[0]!.path).toBe("/?card=3");
    expect(targets[1]!.path).toBe("/docs/?x=1#top");
    expect(snapName(targets[0]!)).toBe("page_landing_card_3");
    expect(snapName(targets[1]!)).toBe("page_docs_x_1_top");
  });

  it("parses section scroll, width, scale, full and viewport flags", () => {
    const { options, targets } = parseSnapArgs(
      ["hero@600", "page:/?os=windows", "--width=390", "--height", "844", "--scale=2", "--full", "--viewport"],
      {},
    );
    expect(options).toEqual({ width: 390, height: 844, scale: 2, full: true, viewport: true });
    expect(targets[0]!.scroll).toBe(600);
    expect(snapName(targets[0]!)).toBe("hero-s600");
    expect(snapName(targets[1]!)).toBe("page_landing_os_windows");
    expect(snapSuffix(options)).toBe("-w390@2x");
  });

  it("respects SNAP_SCROLL and SNAP_SCALE environment fallbacks", () => {
    const { options, targets } = parseSnapArgs(["hero"], { SNAP_SCROLL: "400", SNAP_SCALE: "2" });
    expect(options.scale).toBe(2);
    expect(targets[0]!.legacyScroll).toBe(400);
  });

  it("rejects unknown flags and bad targets", () => {
    expect(() => parseSnapArgs([], {})).toThrow(/no targets/);
    expect(() => parseSnapArgs(["--nope"], {})).toThrow(/unknown flag/);
    expect(() => parseSnapArgs(["page:roadmap"], {})).toThrow(/must start with \//);
    expect(() => parseSnapArgs(["--width=nope", "hero"], {})).toThrow(/bad width/);
  });
});
