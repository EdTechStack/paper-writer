/**
 * Deep links for the Keyboard shortcuts page: 20A–20G (and the old 16D sheet
 * link). The backend's `keyboard_layout()` returns the fixed German layout in
 * `--screen` mode; states here are prepared without a real key press.
 */
import { isMac } from "~/lib/platform";
import { settings } from "~/shell/slots";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { applyShortcuts } from "~/shell/shortcuts";
import { keyLabels } from "./model";
import { prepareShortcutScreen } from "./screenPreset";
import type { ShortcutScreenPreset } from "./types";

/** The left ⌘, or the left Ctrl off the Mac. */
const MOD_CODE = isMac ? "MetaLeft" : "ControlLeft";

function route(ctx: ScreenContext) {
  return { kind: "project" as const, projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" as const };
}

function open(preset: ShortcutScreenPreset, changes?: Record<string, string[]>) {
  prepareShortcutScreen(preset);
  if (changes) applyShortcuts(changes);
  settings.open("shortcuts");
}

const label = (keys: string[]) => keyLabels(keys)[0] ?? keys[0] ?? "";

registerScreen("20A", {
  description: "Settings › Keyboard shortcuts — keyboard (20A)",
  route,
  setup: () => open({}),
});

registerScreen("20B", {
  description: "Settings › Keyboard shortcuts — recording “Back up now” (20B)",
  route,
  setup: () =>
    open({
      layer: "mod+shift",
      heldCodes: ["ShiftLeft", MOD_CODE],
      recording: {
        commandId: "backup.now",
        display: label(["mod+shift+b"]),
        full: true,
        refusal: null,
        prepared: true,
      },
      pressedText: "mod+shift+b",
      scrollTo: "backup.now",
    }),
});

registerScreen("20C", {
  description: "Settings › Keyboard shortcuts — already used, Replace? (20C)",
  route,
  setup: () =>
    open(
      {
        layer: "mod",
        heldCodes: [MOD_CODE],
        recording: {
          commandId: "library.add-paper",
          display: label(["mod+e"]),
          full: true,
          refusal: null,
          prepared: true,
        },
        prompt: {
          commandId: "library.add-paper",
          keys: ["mod+e"],
          keysLabel: label(["mod+e"]),
          otherIds: ["export.pdf"],
          fromRecording: true,
          anchor: null,
          prepared: true,
        },
        pressedText: "mod+e",
        scrollTo: "library.add-paper",
      },
      { "export.pdf": ["mod+e"] },
    ),
});

registerScreen("20D", {
  description: "Settings › Keyboard shortcuts — changed shortcuts (20D)",
  route,
  setup: () =>
    open(
      {
        layer: "mod",
        scrollTo: "export.pdf",
      },
      {
        "export.pdf": ["mod+e"],
        "note.new": [],
        "backup.now": ["mod+shift+b"],
      },
    ),
});

registerScreen("20E", {
  description: "Settings › Keyboard shortcuts — Windows (20E)",
  route,
  setup: () => open({}),
});

registerScreen("20E-linux", {
  description: "Settings › Keyboard shortcuts — Linux (20E)",
  route,
  setup: () => open({}),
});

registerScreen("20F", {
  description: "Settings › Keyboard shortcuts — no result (20F)",
  route,
  setup: () => open({ query: "zettel" }),
});

/** Snapshot window is always 1520×930; 20G shows the 1100×720 narrow window state. */
function prepareNarrowScreen() {
  if (typeof window === "undefined") return;
  const original = window.matchMedia?.bind(window);
  if (original) {
    window.matchMedia = ((media: string) => {
      if (media.includes("1239")) {
        return {
          matches: true,
          media,
          onchange: null,
          addEventListener: () => {},
          removeEventListener: () => {},
          addListener: () => {},
          removeListener: () => {},
          dispatchEvent: () => false,
        } as unknown as MediaQueryList;
      }
      return original(media);
    }) as typeof window.matchMedia;
  }
  const style = document.createElement("style");
  style.id = "shortcuts-20g-window";
  style.textContent = `
    html, body {
      background-color: #DCE4FA;
      background-image: radial-gradient(ellipse 60% 70% at 15% 20%, #A9BEF4 0%, #00000000 70%),
        radial-gradient(ellipse 55% 60% at 90% 95%, #9DB3F0 0%, #00000000 70%),
        linear-gradient(160deg, #C9D6F8 0%, #E9EDFB 55%, #D5DEF9 100%);
      display: flex;
      align-items: center;
      justify-content: center;
    }
    #root {
      flex-shrink: 0;
      width: 1100px;
      height: 720px;
      border-radius: 18px;
      overflow: hidden;
      box-shadow: 0 0 0 0.5px #0000001f, 0 30px 80px #283c8238, 0 8px 24px #283c821a;
    }
  `;
  document.head.appendChild(style);
}

registerScreen("20G", {
  description: "Settings › Keyboard shortcuts — narrow window (20G)",
  route,
  setup: () => {
    prepareNarrowScreen();
    open({ narrow: true });
  },
});

registerScreen("16D", {
  description: "Keyboard Shortcuts — old PC sheet link",
  route,
  setup: () => open({}),
});
