/**
 * App icon set. The C3 rounded mono glyphs (Issue 5a appendix A) live in
 * `./c3` and are re-exported here under the names callers use. Pass
 * `filled` for the selected / toggled-on twin (same glyph when it has none).
 *
 * Glyph → export name (wave 2 reads this):
 *   All Projects       AllProjects
 *   Theses             Cap
 *   Papers & Reports   Doc
 *   Archive            Archive
 *   All Papers         AllPapers
 *   All Notes          AllNotes
 *   Templates          Template
 *   Library            Books
 *   Reading            BookOpen  (also BookOpenSmall)
 *   Notes              Notes
 *   Manuscript         Pencil
 *   Document Settings  DocumentSettings
 *   Citations          Quote
 *   History            Clock
 *   Export             Export
 *   Settings           Gear
 *   Sidebar            SidebarLeft
 *   Preview            PreviewDoc
 *   Notes pane         NotesDoc  (also Reader tool ToolComment)
 *   Folder pane        FolderSmall
 *   Highlight          ToolHighlight
 *   Select (Reader)    ToolSelect
 *   Draw               ToolArea
 *   Pin                Pin
 *   Back               ChevronLeft
 *   Forward            ChevronRight
 *   Search             Search
 *   Add                Plus
 *   Focus              Focus
 *   Milestone          MilestoneFlag  (also MilestoneFlagSm)
 *   Restore            RestoreArrow
 *   Sync               Sync
 *   Account            Person
 *   Copy               Copy  (also CopyBib)
 *   New window         PopOut
 *   Link               LinkChain  (also LinkCopy)
 *   More               MoreDots
 *   Close              Close
 *   Done               Check  (also CheckStatus)
 *   Warning            WarningTriangle
 *   Import             Import
 *   Filter & sort      Filter  (also FilterLines)
 *   Select mode        SelectMode
 *   Create "+"         Create
 */
import type { IconComponent } from "./Icon";
import * as citations from "./citations";
import * as glyphs from "./glyphs";
import * as history from "./history";
import * as nav from "./nav";
import * as notes from "./notes";
import * as onboarding from "./onboarding";
import * as reader from "./reader";

export * from "./citations";
export * from "./glyphs";
export * from "./history";
export * from "./nav";
export * from "./notes";
export * from "./onboarding";
export * from "./reader";
export { createIcon, type Body, type IconComponent, type IconDefinition, type IconProps } from "./Icon";

/** All icons keyed by their kebab-case name (`"book-open"`, `"github"`, …). */
export const icons: Record<string, IconComponent> = Object.fromEntries(
  [
    ...Object.values(glyphs),
    ...Object.values(nav),
    ...Object.values(onboarding),
    ...Object.values(notes),
    ...Object.values(reader),
    ...Object.values(citations),
    ...Object.values(history),
  ].map((c) => [c.iconName, c]),
);

export function iconByName(name: string | null | undefined): IconComponent | undefined {
  return name ? icons[name] : undefined;
}
