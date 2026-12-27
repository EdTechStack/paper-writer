import type { KeyBinding } from "@codemirror/view";
import { editorKeys } from "~/lib/editorKeys";

const run = () => true;
const stock = (keys: string[]): KeyBinding[] => keys.map((key) => ({ key, run }));

describe("CodeMirror stock keys", () => {
  it("takes Mod-[ and Mod-] out on the Mac and off the Mac, keeps the fold keys and the rest", () => {
    const input = stock(["Mod-[", "Mod-]", "Mod-Alt-[", "Cmd-Alt-[", "Ctrl-Alt-[", "Mod-Alt-g", "Alt-ArrowLeft", "Alt-ArrowUp", "Mod-y", "Shift-Mod-k"]);
    expect(editorKeys(input).map((b) => b.key)).toEqual([
      "Mod-Alt-[",
      "Cmd-Alt-[",
      "Ctrl-Alt-[",
      "Mod-Alt-g",
      "Alt-ArrowLeft",
      "Alt-ArrowUp",
      "Mod-y",
      "Shift-Mod-k",
    ]);
    expect(editorKeys(input, false).map((b) => b.key)).toEqual([
      "Mod-[",
      "Mod-]",
      "Cmd-Alt-[",
      "Alt-ArrowUp",
      "Mod-y",
      "Shift-Mod-k",
      "Ctrl-Shift-z",
    ]);
    const untouched = stock(["Shift-Mod-k"]);
    expect(editorKeys(untouched)).toEqual(untouched);
    // Changeable app commands own their standard keys (from COMMANDS, not a hand list).
    expect(editorKeys(stock(["Mod-b", "Mod-i", "Mod-/", "Shift-Mod-g"])).map((b) => b.key)).toEqual([]);
    // Off the Mac Ctrl+[ / Ctrl+] keep changing the indent.
    expect(editorKeys(stock(["Mod-[", "Mod-]"]), false).map((b) => b.key)).toEqual(["Mod-[", "Mod-]", "Ctrl-Shift-z"]);
    // On the Mac ⌘[ / ⌘] are Back/Forward, not indent.
    expect(editorKeys(stock(["Mod-[", "Mod-]"]))).toEqual([]);
  });
});
