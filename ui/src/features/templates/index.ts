/** Templates gallery (Issue 1 §6.3, artboard 00D). Imported once at startup (`main.tsx`). */
import { registerView } from "~/shell/router";
import { registerScreen } from "~/shell/screens";
import { setImportErrorForScreen, setTemplatesEngineForScreen, TemplatesGallery } from "./TemplatesGallery";

registerView("templates", TemplatesGallery);

registerScreen("00D", {
  description: "Templates gallery",
  route: { kind: "templates" },
});

registerScreen("00D-tex", {
  description: "Templates gallery filtered to LaTeX",
  route: () => {
    setTemplatesEngineForScreen("latex");
    return { kind: "templates" };
  },
});

/** 6b Group B: an imported LaTeX template in the gallery, and the import error. */
registerScreen("00Q-tex", {
  description: "Templates — imported LaTeX template",
  route: () => {
    setTemplatesEngineForScreen("latex");
    return { kind: "templates" };
  },
  setup: () => setImportErrorForScreen(null),
});

registerScreen("00Q-tex-error", {
  description: "Templates — import error (no .cls/.sty and no main.tex)",
  route: () => {
    setTemplatesEngineForScreen("latex");
    return { kind: "templates" };
  },
  setup: () => setImportErrorForScreen("This folder has no .cls or .sty file and no main.tex."),
});
