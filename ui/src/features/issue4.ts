/**
 * Issue 4 feature registration (History + Sync & backup) is a separate chunk:
 * the shell needs only the small stores/components, not the history view,
 * conflict sheet and settings pane on the first-paint path.
 */
export const loadIssue4 = () => Promise.all([import("./sync"), import("./history")]);
