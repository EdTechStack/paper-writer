/** Platform modifier and key signs, built from code points so no literal stays in product code. */
const cp = (code: number) => String.fromCodePoint(code);

export const MOD_SYMBOLS = {
  mod: cp(0x2318), // Command
  ctrl: cp(0x2303), // Control
  alt: cp(0x2325), // Option
  shift: cp(0x21e7), // Shift
} as const;

export const KEY_SYMBOLS = {
  bksp: cp(0x232b), // Backspace
  tab: cp(0x21e5), // Tab
  enter: cp(0x21a9), // Return
  caps: cp(0x21ea), // Caps Lock
} as const;
