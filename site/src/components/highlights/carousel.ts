/**
 * Highlights carousel state (board a2TZG / a2X9T).
 * Pure reducer so wrap, jump and the autoplay pause rules are unit-tested.
 */
export const CARD_COUNT = 7;
export const AUTOPLAY_MS = 5000;
/** Share of the card that must be visible before autoplay starts. */
export const AUTOPLAY_VISIBLE_RATIO = 0.4;

export interface CarouselState {
  index: number;
  count: number;
  /** User intent: true = play, false = paused. */
  playing: boolean;
  inView: boolean;
  hovered: boolean;
  focused: boolean;
  reducedMotion: boolean;
}

export type CarouselAction =
  | { type: "next" }
  | { type: "prev" }
  | { type: "jump"; index: number }
  | { type: "play" }
  | { type: "togglePlay" }
  | { type: "setInView"; value: boolean }
  | { type: "setHovered"; value: boolean }
  | { type: "setFocused"; value: boolean }
  | { type: "setReducedMotion"; value: boolean };

export function wrapIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  return ((index % count) + count) % count;
}

/** `#highlights-3` -> zero-based card index 2, or null for anything else. */
export function parseHighlightHash(hash: string, count = CARD_COUNT): number | null {
  const match = /^#highlights-(\d+)$/.exec(hash);
  if (!match) return null;
  const card = Number(match[1]);
  return card >= 1 && card <= count ? card - 1 : null;
}

export function initialCarouselState(count = CARD_COUNT, reducedMotion = false): CarouselState {
  return {
    index: 0,
    count,
    playing: !reducedMotion,
    inView: false,
    hovered: false,
    focused: false,
    reducedMotion,
  };
}

/** Autoplay runs only when the user wants it, the card is on screen, and nothing holds it. */
export function isAutoplaying(state: CarouselState): boolean {
  return state.playing && state.inView && !state.hovered && !state.focused && !state.reducedMotion;
}

export function carouselReducer(state: CarouselState, action: CarouselAction): CarouselState {
  switch (action.type) {
    case "next":
      return { ...state, index: wrapIndex(state.index + 1, state.count) };
    case "prev":
      return { ...state, index: wrapIndex(state.index - 1, state.count) };
    case "jump":
      if (!Number.isInteger(action.index) || action.index < 0 || action.index >= state.count) return state;
      return { ...state, index: action.index };
    case "play":
      // Menu jumps turn autoplay back on; reduced motion keeps it off.
      if (state.reducedMotion || state.playing) return state;
      return { ...state, playing: true };
    case "togglePlay":
      // Reduced motion: autoplay stays off.
      if (state.reducedMotion) return state;
      return { ...state, playing: !state.playing };
    case "setInView":
      return state.inView === action.value ? state : { ...state, inView: action.value };
    case "setHovered":
      return state.hovered === action.value ? state : { ...state, hovered: action.value };
    case "setFocused":
      return state.focused === action.value ? state : { ...state, focused: action.value };
    case "setReducedMotion":
      if (state.reducedMotion === action.value) return state;
      return { ...state, reducedMotion: action.value, playing: action.value ? false : state.playing };
  }
}
