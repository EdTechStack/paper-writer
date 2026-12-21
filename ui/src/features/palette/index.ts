/**
 * ⌘K palette (00F). Registers the content into the shell's palette slot and the
 * `00F` deep link. Sections: Actions + Projects (Issue 1, `./sections`), Papers,
 * Highlights, Notes, Manuscript (Issue 3, `./research`).
 */
import { palette } from "~/shell/slots";
import { setProjectNav } from "~/shell/projectNav";
import { registerScreen } from "~/shell/screens";
import { CommandPalette, setInitialPaletteQuery } from "./CommandPalette";
import "./research";

export { setInitialPaletteQuery } from "./CommandPalette";
export {
  registerPaletteSection,
  runPaletteItem,
  type PaletteRowProps,
  type PaletteSectionSpec,
} from "./sections";

palette.register(CommandPalette);

// 00F is drawn over the Manuscript (03A) with OUTLINE: "granularity" across papers,
// highlights, notes and manuscript (seeded demo data).
registerScreen("00F", {
  description: "⌘K palette: “granularity” across papers, highlights, notes, manuscript",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
  setup: () => {
    setProjectNav({
      counts: { library: 128, reading: 3, notes: 46, citations: 64, history: "v24" },
      outline: [
        { number: 1, title: "Introduction", done: true },
        { number: 2, title: "Background", done: true },
        {
          number: 3,
          title: "Retrieval Strategies",
          current: true,
          progress: 0.6,
          sections: ["3.1 Sequence vs. token", "3.2 Critique & filtering"],
        },
        { number: 4, title: "Evaluation" },
        { number: 5, title: "Discussion" },
        { number: 6, title: "Conclusion" },
      ],
    });
    setInitialPaletteQuery("granularity");
    palette.open();
  },
});
