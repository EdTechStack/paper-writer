import { render } from "@solidjs/testing-library";
import { announce, announced, LiveRegion } from "../LiveRegion";

describe("live regions", () => {
  beforeEach(() => {
    announce("");
    announce("", { priority: "assertive" });
  });

  it("exposes one polite and one assertive region", () => {
    const { container } = render(() => <LiveRegion />);
    const regions = container.querySelectorAll("[aria-live]");
    expect(regions).toHaveLength(2);
    expect(regions[0]).toHaveAttribute("aria-live", "polite");
    expect(regions[0]).toHaveAttribute("role", "status");
    expect(regions[1]).toHaveAttribute("aria-live", "assertive");
    expect(regions[1]).toHaveAttribute("role", "alert");
  });

  it("puts a message in the polite region", () => {
    render(() => <LiveRegion />);
    announce("Compiled · 42 pages", { key: "compile" });
    expect(announced.polite()).toBe("Compiled · 42 pages");
    expect(announced.assertive()).toBe("");
  });

  it("routes errors to the assertive region", () => {
    render(() => <LiveRegion />);
    announce("Compile failed · line 24", { priority: "assertive" });
    expect(announced.assertive()).toBe("Compile failed · line 24");
  });

  it("does not repeat an identical message for the same key", () => {
    const changes: string[] = [];
    announce("Saved", { key: "autosave" });
    changes.push(announced.polite());
    announce("Saved", { key: "autosave" });
    changes.push(announced.polite());
    expect(changes).toEqual(["Saved", "Saved"]);
    // A different text for the same key is announced.
    announce("Version v24 saved", { key: "autosave" });
    expect(announced.polite()).toBe("Version v24 saved");
  });
});
