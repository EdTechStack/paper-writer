import { dispatch } from "../actions";
import { installDefaultActions } from "../defaults";
import { announced } from "../LiveRegion";
import { applyZoom, zoom } from "../zoom";

describe("zoom actions", () => {
  beforeEach(() => {
    installDefaultActions();
    applyZoom(1);
  });

  it("steps up, down and back to actual size", () => {
    dispatch("view.zoom-in");
    expect(zoom()).toBe(1.1);
    dispatch("view.zoom-in");
    expect(zoom()).toBe(1.2);
    dispatch("view.zoom-out");
    expect(zoom()).toBe(1.1);
    dispatch("view.zoom-reset");
    expect(zoom()).toBe(1);
  });

  it("announces the new level for VoiceOver", () => {
    dispatch("view.zoom-in");
    expect(announced.polite()).toBe("UI zoom 110 percent");
    dispatch("view.zoom-reset");
    expect(announced.polite()).toBe("UI zoom 100 percent");
  });
});
