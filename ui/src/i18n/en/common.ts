/**
 * Shared UI strings (buttons, generic labels, component chrome).
 * Owner: a11y-core in wave 1, then area-shell (see docs/plan/05-agent-brief.md).
 *
 * Typographic quotes (’ “ ”) and `·` separators exactly as in Paper.
 * Interpolation: `{name}`; plurals: `{ one, other }` (use `tn()`).
 */
export const common = {
  "common.cancel": "Cancel",
  "common.close": "Close",
  "common.done": "Done",
  "common.loading": "Loading",
  "common.working": "Working",
  "common.inProgress": "In progress",
  "common.waiting": "Waiting",
  "common.failed": "Failed",
  "common.comingSoon": "Coming soon",
  "common.comingSoonTooltip": "Coming in a later update.",
  "common.unofficial": "Unofficial",
  "common.unofficialDisclaimer":
    "Community template, not endorsed by the University of Münster. Check your examination office's requirements.",
  "common.noMatches": "No matches",
  "common.filter": "Filter:",
  "common.notifications": "Notifications",
  "common.navigation": "Navigation",
  "common.back": "Back ({back})",
  "common.forward": "Forward ({forward})",
  "common.search": "Search",
  "common.settings": "Settings",
  "common.choose": "Choose…",
  "common.progress": "Progress",

  "recovery.crash.title": "Paper Writer quit unexpectedly",
  "recovery.crash.showLog": "Show log",
  "recovery.crash.todayAt": "Today at {time}",
  "recovery.crash.dateAt": "{date} at {time}",
  "recovery.crash.dismiss": "Dismiss",
  "recovery.repair.message":
    "Your project settings were damaged. Paper Writer restored the last good copy.",
  "recovery.repair.showDetails": "Show details",
  "recovery.repair.dismiss": "Dismiss",
  "recovery.repair.sheet.title": "Restored project settings",
  "recovery.repair.sheet.intro":
    "The damaged file was replaced with the last good copy. The copy from before the repair is still on disk.",
  "recovery.repair.sheet.damaged": "Damaged file",
  "recovery.repair.sheet.restoredFrom": "Restored from",
  "recovery.repair.sheet.keptAs": "Damaged copy kept as",
  "recovery.repair.sheet.showInFinder": { mac: "Show in Finder", windows: "Show in Explorer", linux: "Show in file manager" },
  "recovery.repair.sheet.close": "Close",
} as const;
