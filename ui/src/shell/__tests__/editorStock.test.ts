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
    expect(editorKeys(input, false).map((b) => b.key)).toEqual(["Cmd-Alt-[", "Alt-ArrowUp", "Mod-y", "Shift-Mod-k", "Ctrl-Shift-z"]);
    const untouched = stock(["Mod-b", "Shift-Mod-k"]);
    expect(editorKeys(untouched)).toBe(untouched);
    expect(editorKeys(stock(["Mod-["]), false)).toEqual([{ key: "Ctrl-Shift-z", run: expect.any(Function), preventDefault: true }]);
  });
});
