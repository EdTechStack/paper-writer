/**
 * Browser-saving UI (Issue 14): Settings section, setup sheet, onboarding card
 * and the quiet links. Imported once for its side effects (startup.ts).
 */
import { registerOverlay } from "~/shell/slots";
import { SetupSheetHost } from "./SetupSheet";
import { listenBrowserChanged } from "./store";
import "./screens";

registerOverlay("browser-setup", SetupSheetHost);
listenBrowserChanged();

export { BrowserSection } from "./BrowserSection";
export { BrowserCard } from "./BrowserCard";
export { BrowserLink } from "./BrowserLink";
