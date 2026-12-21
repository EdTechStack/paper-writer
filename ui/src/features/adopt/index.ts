/**
 * 6b adopt feature: Set up LaTeX project (00N-tex), Import from Overleaf
 * (00P-tex) and their deep links. Loaded with the projects feature.
 */
import { registerAction } from "~/shell/actions";
import { registerOverlay } from "~/shell/slots";
import { AdoptSheetHost } from "./AdoptSheet";
import { OverleafSheetHost } from "./OverleafSheet";
import { openOverleafSheet } from "./request";
import "./screens";

registerOverlay("adopt-project", AdoptSheetHost);
registerOverlay("overleaf-import", OverleafSheetHost);

// File › Import from Overleaf… (crates/app/src/menu.rs) and the ⌘K action.
registerAction("project.import-overleaf", () => openOverleafSheet());
