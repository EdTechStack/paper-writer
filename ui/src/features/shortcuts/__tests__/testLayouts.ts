import type { KeyboardLayout, LayoutKey } from "~/ipc/client";

type Pair = [label: string, shifted: string];

const ANSI_ROWS = [
  ["Backquote", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal"],
  ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight", "Backslash"],
  ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote"],
  ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"],
  ["Space"],
];

const ISO_ROWS = [
  ["Backquote", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal"],
  ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight"],
  ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "Backslash"],
  ["IntlBackslash", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"],
  ["Space"],
];

const US: Record<string, Pair> = {
  Backquote: ["`", "~"], Digit1: ["1", "!"], Digit2: ["2", "@"], Digit3: ["3", "#"], Digit4: ["4", "$"],
  Digit5: ["5", "%"], Digit6: ["6", "^"], Digit7: ["7", "&"], Digit8: ["8", "*"], Digit9: ["9", "("],
  Digit0: ["0", ")"], Minus: ["-", "_"], Equal: ["=", "+"], KeyQ: ["q", "Q"], KeyW: ["w", "W"],
  KeyE: ["e", "E"], KeyR: ["r", "R"], KeyT: ["t", "T"], KeyY: ["y", "Y"], KeyU: ["u", "U"],
  KeyI: ["i", "I"], KeyO: ["o", "O"], KeyP: ["p", "P"], BracketLeft: ["[", "{"], BracketRight: ["]", "}"],
  Backslash: ["\\", "|"], KeyA: ["a", "A"], KeyS: ["s", "S"], KeyD: ["d", "D"], KeyF: ["f", "F"],
  KeyG: ["g", "G"], KeyH: ["h", "H"], KeyJ: ["j", "J"], KeyK: ["k", "K"], KeyL: ["l", "L"],
  Semicolon: [";", ":"], Quote: ["'", "\""], KeyZ: ["z", "Z"], KeyX: ["x", "X"], KeyC: ["c", "C"],
  KeyV: ["v", "V"], KeyB: ["b", "B"], KeyN: ["n", "N"], KeyM: ["m", "M"], Comma: [",", "<"],
  Period: [".", ">"], Slash: ["/", "?"], Space: [" ", " "],
};

const DE: Record<string, Pair> = {
  Backquote: ["^", "°"], Digit1: ["1", "!"], Digit2: ["2", "\""], Digit3: ["3", "§"], Digit4: ["4", "$"],
  Digit5: ["5", "%"], Digit6: ["6", "&"], Digit7: ["7", "/"], Digit8: ["8", "("], Digit9: ["9", ")"],
  Digit0: ["0", "="], Minus: ["ß", "?"], Equal: ["´", "`"], KeyQ: ["q", "Q"], KeyW: ["w", "W"],
  KeyE: ["e", "E"], KeyR: ["r", "R"], KeyT: ["t", "T"], KeyY: ["z", "Z"], KeyU: ["u", "U"],
  KeyI: ["i", "I"], KeyO: ["o", "O"], KeyP: ["p", "P"], BracketLeft: ["ü", "Ü"], BracketRight: ["+", "*"],
  Backslash: ["#", "'"], KeyA: ["a", "A"], KeyS: ["s", "S"], KeyD: ["d", "D"], KeyF: ["f", "F"],
  KeyG: ["g", "G"], KeyH: ["h", "H"], KeyJ: ["j", "J"], KeyK: ["k", "K"], KeyL: ["l", "L"],
  Semicolon: ["ö", "Ö"], Quote: ["ä", "Ä"], IntlBackslash: ["<", ">"], KeyZ: ["y", "Y"], KeyX: ["x", "X"],
  KeyC: ["c", "C"], KeyV: ["v", "V"], KeyB: ["b", "B"], KeyN: ["n", "N"], KeyM: ["m", "M"],
  Comma: [",", ";"], Period: [".", ":"], Slash: ["-", "_"], Space: [" ", " "],
};

const FR: Record<string, Pair> = {
  Backquote: ["²", ""], Digit1: ["&", "1"], Digit2: ["é", "2"], Digit3: ["\"", "3"], Digit4: ["'", "4"],
  Digit5: ["(", "5"], Digit6: ["-", "6"], Digit7: ["è", "7"], Digit8: ["_", "8"], Digit9: ["ç", "9"],
  Digit0: ["à", "0"], Minus: [")", "°"], Equal: ["=", "+"], KeyQ: ["a", "A"], KeyW: ["z", "Z"],
  KeyE: ["e", "E"], KeyR: ["r", "R"], KeyT: ["t", "T"], KeyY: ["y", "Y"], KeyU: ["u", "U"],
  KeyI: ["i", "I"], KeyO: ["o", "O"], KeyP: ["p", "P"], BracketLeft: ["^", "¨"], BracketRight: ["$", "£"],
  KeyA: ["q", "Q"], KeyS: ["s", "S"], KeyD: ["d", "D"], KeyF: ["f", "F"], KeyG: ["g", "G"],
  KeyH: ["h", "H"], KeyJ: ["j", "J"], KeyK: ["k", "K"], KeyL: ["l", "L"], Semicolon: ["m", "M"],
  Quote: ["ù", "%"], Backslash: ["*", "µ"], IntlBackslash: ["<", ">"], KeyZ: ["w", "W"], KeyX: ["x", "X"],
  KeyC: ["c", "C"], KeyV: ["v", "V"], KeyB: ["b", "B"], KeyN: ["n", "N"], KeyM: [",", "?"],
  Comma: [";", "."], Period: [":", "/"], Slash: ["!", "§"], Space: [" ", " "],
};

function build(shape: "ansi" | "iso", table: Record<string, Pair>): KeyboardLayout {
  const rows = shape === "ansi" ? ANSI_ROWS : ISO_ROWS;
  const keys: LayoutKey[] = rows.flat().map((code) => {
    const [label, shifted] = table[code] ?? ["", ""];
    return { code, label, shifted };
  });
  return { source: "fixed", shape, keys };
}

export const US_ANSI: KeyboardLayout = build("ansi", US);
export const DE_ISO: KeyboardLayout = build("iso", DE);
export const FR_ISO: KeyboardLayout = build("iso", FR);
