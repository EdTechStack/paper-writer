/** Reader icons: C3 rounded tools (Issue 5a) plus small chip glyphs. */
import { createIcon } from "./Icon";

export { Copy, Filter as FilterLines, NotesDoc as ToolComment, ToolArea, ToolHighlight, ToolSelect } from "./c3";

export const ChevronRightTiny = createIcon("chevron-right-tiny", 10, 10, (sw) => (
  <path d="M3.5 2l3 3-3 3" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

export const CheckboxTick = createIcon("checkbox-tick", 10, 10, (sw) => (
  <path d="M2 5.2l2 2 4-4.4" stroke-width={sw(1.6)} stroke-linecap="round" stroke-linejoin="round" />
));
