import { describe, expect, it } from "vitest";
import {
  AUTOPLAY_MS,
  AUTOPLAY_VISIBLE_RATIO,
  CARD_COUNT,
  carouselReducer,
  initialCarouselState,
  isAutoplaying,
  parseHighlightHash,
  wrapIndex,
  type CarouselAction,
  type CarouselState,
} from "./carousel";

const run = (state: CarouselState, ...actions: CarouselAction[]) =>
  actions.reduce(carouselReducer, state);

const visible = (state = initialCarouselState()) => run(state, { type: "setInView", value: true });

describe("highlights carousel reducer", () => {
  it("uses seven cards and a 5 s autoplay step", () => {
    expect(CARD_COUNT).toBe(7);
    expect(AUTOPLAY_MS).toBe(5000);
  });

  it("waits until 40 % of the card is in view before autoplay", () => {
    expect(AUTOPLAY_VISIBLE_RATIO).toBe(0.4);
  });

  it("starts on card 1, playing but waiting until it is on screen", () => {
    const state = initialCarouselState();
    expect(state.index).toBe(0);
    expect(state.playing).toBe(true);
    expect(isAutoplaying(state)).toBe(false);
    expect(isAutoplaying(visible(state))).toBe(true);
  });

  it("moves next and prev, wrapping at both ends", () => {
    const first = visible();
    expect(run(first, { type: "next" }).index).toBe(1);
    expect(run(first, { type: "prev" }).index).toBe(6);
    const last = { ...first, index: 6 };
    expect(run(last, { type: "next" }).index).toBe(0);
    expect(run({ ...first, index: 1 }, { type: "prev" }).index).toBe(0);
  });

  it("jumps to a dot and ignores out-of-range indices", () => {
    const state = visible();
    expect(run(state, { type: "jump", index: 4 }).index).toBe(4);
    expect(run(state, { type: "jump", index: -1 })).toBe(state);
    expect(run(state, { type: "jump", index: 7 })).toBe(state);
    expect(run(state, { type: "jump", index: 1.5 })).toBe(state);
  });

  it("wraps indices in both directions", () => {
    expect(wrapIndex(-1, 7)).toBe(6);
    expect(wrapIndex(7, 7)).toBe(0);
    expect(wrapIndex(15, 7)).toBe(1);
  });

  it("pauses autoplay when off screen and resumes when back in view", () => {
    const state = visible();
    const away = run(state, { type: "setInView", value: false });
    expect(isAutoplaying(away)).toBe(false);
    expect(isAutoplaying(run(away, { type: "setInView", value: true }))).toBe(true);
  });

  it("pauses autoplay on hover and focus, and resumes after both clear", () => {
    const state = visible();
    const hovered = run(state, { type: "setHovered", value: true });
    expect(isAutoplaying(hovered)).toBe(false);
    const both = run(hovered, { type: "setFocused", value: true });
    expect(isAutoplaying(both)).toBe(false);
    const unfocused = run(both, { type: "setFocused", value: false });
    expect(isAutoplaying(unfocused)).toBe(false);
    expect(isAutoplaying(run(unfocused, { type: "setHovered", value: false }))).toBe(true);
  });

  it("toggles play/pause without changing the card", () => {
    const state = visible();
    const paused = run(state, { type: "togglePlay" });
    expect(paused.playing).toBe(false);
    expect(paused.index).toBe(0);
    expect(isAutoplaying(paused)).toBe(false);
    expect(run(paused, { type: "togglePlay" }).playing).toBe(true);
  });

  it("keeps autoplay off for reduced motion and ignores play presses", () => {
    const state = visible();
    const reduced = run(state, { type: "setReducedMotion", value: true });
    expect(reduced.playing).toBe(false);
    expect(isAutoplaying(reduced)).toBe(false);
    expect(run(reduced, { type: "togglePlay" })).toBe(reduced);
    expect(initialCarouselState(CARD_COUNT, true).playing).toBe(false);
  });

  it("does not restart autoplay by itself when reduced motion turns off", () => {
    const reduced = run(visible(), { type: "setReducedMotion", value: true });
    const back = run(reduced, { type: "setReducedMotion", value: false });
    expect(back.playing).toBe(false);
    expect(isAutoplaying(back)).toBe(false);
    expect(isAutoplaying(run(back, { type: "togglePlay" }))).toBe(true);
  });

  it("keeps the play intent across next, prev and jump", () => {
    const paused = run(visible(), { type: "togglePlay" });
    expect(run(paused, { type: "next" }).playing).toBe(false);
    expect(run(paused, { type: "prev" }).playing).toBe(false);
    expect(run(paused, { type: "jump", index: 3 }).playing).toBe(false);
  });
});

describe("highlight deep links", () => {
  it("parses #highlights-<n> to a zero-based card index", () => {
    expect(parseHighlightHash("#highlights-1")).toBe(0);
    expect(parseHighlightHash("#highlights-3")).toBe(2);
    expect(parseHighlightHash("#highlights-7")).toBe(6);
    expect(parseHighlightHash("#highlights-3", 7)).toBe(2);
  });

  it("ignores other hashes and out-of-range cards", () => {
    expect(parseHighlightHash("")).toBeNull();
    expect(parseHighlightHash("#highlights")).toBeNull();
    expect(parseHighlightHash("#highlights-0")).toBeNull();
    expect(parseHighlightHash("#highlights-8")).toBeNull();
    expect(parseHighlightHash("#highlights-x")).toBeNull();
    expect(parseHighlightHash("#other-3")).toBeNull();
  });
});

describe("play action", () => {
  it("turns autoplay back on after a pause or menu jump", () => {
    const paused = run({ ...visible(), index: 4 }, { type: "togglePlay" });
    expect(paused.playing).toBe(false);
    const resumed = run(paused, { type: "play" });
    expect(resumed.playing).toBe(true);
    expect(resumed.index).toBe(4);
    expect(run(resumed, { type: "play" })).toBe(resumed);
  });

  it("keeps autoplay off for reduced motion", () => {
    const reduced = run(visible(), { type: "setReducedMotion", value: true });
    expect(run(reduced, { type: "play" })).toBe(reduced);
  });
});
