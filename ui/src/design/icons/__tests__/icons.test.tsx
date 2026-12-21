import { render } from "@solidjs/testing-library";
import * as all from "..";

/**
 * Appendix A glyphs exposed by canonical export name. `on` glyphs have a
 * filled twin; the rest render the same body for `filled`.
 */
const C3 = {
  AllProjects: true,
  Cap: true,
  Doc: true,
  Archive: true,
  AllPapers: true,
  AllNotes: true,
  Template: true,
  Books: true,
  BookOpen: true,
  Notes: true,
  Pencil: true,
  DocumentSettings: true,
  Quote: true,
  Clock: true,
  Export: true,
  Gear: true,
  SidebarLeft: true,
  PreviewDoc: true,
  NotesDoc: true,
  FolderSmall: true,
  ToolHighlight: true,
  ToolSelect: true,
  ToolArea: true,
  Pin: true,
  ChevronLeft: false,
  ChevronRight: false,
  Search: false,
  Plus: false,
  Focus: false,
  MilestoneFlag: false,
  RestoreArrow: false,
  Sync: false,
  Person: false,
  Copy: false,
  PopOut: false,
  LinkChain: false,
  MoreDots: false,
  Close: false,
  Check: false,
  WarningTriangle: false,
  Import: false,
  Filter: false,
  SelectMode: true,
  Create: false,
} as const;

type Name = keyof typeof C3;
const names = Object.keys(C3) as Name[];

function svgOf(node: () => unknown) {
  const { container } = render(node as () => never);
  const svg = container.querySelector("svg");
  if (!svg) throw new Error("icon rendered no svg");
  return svg;
}

describe("C3 rounded icon set", () => {
  it("exports every appendix glyph", () => {
    for (const name of names) {
      const Icon = all[name];
      expect(Icon, name).toBeTypeOf("function");
      expect(Icon.iconName, name).toBeTruthy();
    }
  });

  it("renders outline by default and the on-paths when filled", () => {
    for (const name of names) {
      const Icon = all[name];
      const off = svgOf(() => <Icon />);
      expect(off.getAttribute("data-icon"), name).toBe(Icon.iconName);
      expect(off.getAttribute("data-filled"), name).toBeNull();
      expect(off.children.length, name).toBeGreaterThan(0);

      const on = svgOf(() => <Icon filled />);
      expect(on.getAttribute("data-icon"), name).toBe(Icon.iconName);
      expect(on.getAttribute("data-filled"), name).toBe("true");
      expect(on.children.length, name).toBeGreaterThan(0);

      if (C3[name]) expect(on.innerHTML, `${name} on paths`).not.toBe(off.innerHTML);
      else expect(on.innerHTML, `${name} has no on form`).toBe(off.innerHTML);
    }
  });

  it("keeps stroke 2 on the 24 grid and no icon colour in the outline form", () => {
    for (const name of names) {
      const Icon = all[name];
      const off = svgOf(() => <Icon />);
      expect(off.getAttribute("viewBox"), name).toBe("0 0 24 24");
      expect(off.getAttribute("stroke-width"), name).toBe(name === "Create" ? "2.2" : "2");
      expect(off.getAttribute("stroke-linecap"), name).toBe("round");
      expect(off.getAttribute("stroke-linejoin"), name).toBe("round");
      expect(off.getAttribute("fill"), name).toBe("none");
      expect(off.getAttribute("stroke"), name).toBe("currentColor");
      expect(off.innerHTML, `${name} uses currentColor only`).not.toMatch(/#[0-9a-f]{3,8}|var\(--/i);
    }
  });
});
