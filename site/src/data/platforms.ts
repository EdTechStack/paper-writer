import { product } from "~/data/product";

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
  /** System the main download needs. */
  requires: string;
  /** Processor (and format) of the main download. */
  runsOn: string;
  /** Size of the main download, rounded. */
  downloadMb: number;
};

const latest = `${product.releasesUrl}/latest/download/`;

export const platforms: Record<PlatformId, Platform> = {
  mac: {
    id: "mac",
    label: "Mac",
    state: "available",
    href: product.macDownloadUrl,
    cta: "Download for Mac",
    status: "Available now",
    requires: "macOS 14 or later",
    runsOn: product.macArch,
    downloadMb: product.downloadMb,
  },
  windows: {
    id: "windows",
    label: "Windows",
    state: "available",
    href: `${latest}PaperWriter-windows-x64.exe`,
    cta: "Download for Windows",
    status: "Available now",
    requires: "Windows 11",
    runsOn: "x64",
    downloadMb: 15,
  },
  linux: {
    id: "linux",
    label: "Linux",
    state: "available",
    href: `${product.linuxDownloadBase}x64.AppImage`,
    cta: "Download for Linux",
    status: "Available now",
    requires: "Ubuntu, Debian or Fedora",
    runsOn: "x64 AppImage",
    downloadMb: 102,
  },
};

/** Every other installer, listed under the downloads row. */
export const otherDownloads: { label: string; href: string }[] = [
  { label: "Windows ARM64", href: `${latest}PaperWriter-windows-arm64.exe` },
  { label: "Linux .deb x64", href: `${product.linuxDownloadBase}x64.deb` },
  { label: "Linux .deb ARM64", href: `${product.linuxDownloadBase}arm64.deb` },
  { label: "Linux .rpm x64", href: `${product.linuxDownloadBase}x64.rpm` },
  { label: "Linux .rpm ARM64", href: `${product.linuxDownloadBase}arm64.rpm` },
  { label: "Linux AppImage ARM64", href: `${product.linuxDownloadBase}arm64.AppImage` },
];

export const platformOrder: PlatformId[] = ["mac", "windows", "linux"];
