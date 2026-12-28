/** Shared page state types for the shortcuts UI. */
export type RecordingRefusal = { keys: string; message: string };

export type RecordingState = {
  commandId: string;
  /** Label shown in the recording field: held modifiers ("⇧⌘") or full combo ("⇧⌘B"). */
  display: string;
  full: boolean;
  refusal: RecordingRefusal | null;
  /** Deep-link state: drawn without installing real key listeners. */
  prepared?: boolean;
};

export type ReplacePromptState = {
  commandId: string;
  keys: string[];
  keysLabel: string;
  otherIds: string[];
  fromRecording: boolean;
  anchor: HTMLElement | null;
  prepared?: boolean;
};

export type ShortcutScreenPreset = {
  query?: string;
  place?: "all" | "everywhere" | "writing" | "reading" | "history";
  layer?: string;
  /** Physical modifier codes held for prepared recording states (left/right keys). */
  heldCodes?: string[];
  recording?: RecordingState;
  prompt?: ReplacePromptState;
  scrollTo?: string;
  pressedText?: string;
  narrow?: boolean;
};
