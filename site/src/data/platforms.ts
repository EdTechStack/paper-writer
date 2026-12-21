/** Platform states for the OS switcher, download bar, tech grid and downloads row. */
export type PlatformId = "mac" | "windows" | "linux";
export type PlatformState = "available" | "in-progress" | "planned";

export type Platform = {
  id: PlatformId;
  label: string;
  state: PlatformState;
  /** Where the primary button goes. */
  href: string;
  /** Button label in the hero download bar. */
  cta: string;
  /** Status line under the name ("Available now", "In progress", "Coming soon"). */
  status: string;
};

export const platforms: Record<PlatformId, Platform> = {
  mac: {
    id: "mac",
    label: "Mac",
    state: "available",
    href: "https://github.com/EdTechStack/paper-writer/releases/latest/download/PaperWriter-mac.dmg",
    cta: "Download for Mac",
    status: "Available now",
  },
  windows: {
    id: "windows",
    label: "Windows",
    state: "in-progress",
    href: "/paper-writer/roadmap/#windows",
    cta: "See the roadmap",
    status: "In progress",
  },
  linux: {
    id: "linux",
    label: "Linux",
    state: "in-progress",
    href: "/paper-writer/roadmap/#linux",
    cta: "See the roadmap",
    status: "In progress",
  },
};

export const platformOrder: PlatformId[] = ["mac", "windows", "linux"];
