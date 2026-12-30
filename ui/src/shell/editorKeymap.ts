/**
 * CodeMirror integration for the one command map: `editorKeys(place, handlers)`
 * returns a stable extension that asks `matchCommand(event, place)` at each key
 * press. Nothing to reconfigure, so switching states, other views and undo
 * history all share the live map.
 */
import { Prec, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { CommandPlace } from "./keyboardMap";
import { matchCommand } from "./shortcuts";

export type EditorHandlers = Record<string, (view: EditorView) => boolean>;

export function editorKeys(place: CommandPlace, handlers: EditorHandlers): Extension {
  return Prec.highest(
    EditorView.domEventHandlers({
      keydown(event, view) {
        const id = matchCommand(event, place);
        if (!id) return false;
        const handler = handlers[id];
        if (!handler) return false;
        if (!handler(view)) return false;
        event.preventDefault();
        return true;
      },
    }),
  );
}
