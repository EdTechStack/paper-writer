/**
 * Downloads section content: icon row links and the four spec columns.
 * Facts come from `~/data/product` and `~/data/platforms`; nothing is retyped here.
 */
import { platforms } from "~/data/platforms";
import { product } from "~/data/product";

export type DownloadItemId = "mac" | "windows" | "linux" | "source" | "templates" | "guide";

export type DownloadItem = {
  id: DownloadItemId;
  label: string;
  href: string;
  note: string;
  tone: "link" | "muted";
};

export type DownloadSpec = {
  id: "requires" | "runsOn" | "download" | "license";
  label: string;
  value: string;
};

export const docsBase = "/paper-writer/docs/";

export function downloadItems(): DownloadItem[] {
  return [
    {
      id: "mac",
      label: platforms.mac.label,
      href: platforms.mac.href,
      note: "Download \u203A",
      tone: "link",
    },
    {
      id: "windows",
      label: platforms.windows.label,
      href: platforms.windows.href,
      note: "Download \u203A",
      tone: "link",
    },
    {
      id: "linux",
      label: platforms.linux.label,
      href: platforms.linux.href,
      note: "Download \u203A",
      tone: "link",
    },
    {
      id: "source",
      label: "Source code",
      href: product.repoUrl,
      note: "GitHub \u203A",
      tone: "link",
    },
    {
      id: "templates",
      label: "Templates",
      href: `${docsBase}templates/`,
      note: "Browse \u203A",
      tone: "link",
    },
    {
      id: "guide",
      label: "User guide",
      href: docsBase,
      note: "Read \u203A",
      tone: "link",
    },
  ];
}

export function downloadSpecs(): DownloadSpec[] {
  return [
    { id: "requires", label: "Requires", value: "macOS 14, Windows 11 or Linux" },
    { id: "runsOn", label: "Runs on", value: "Apple silicon, x64 and ARM64" },
    { id: "download", label: "Download", value: `From ${platforms.windows.downloadMb} MB, updates itself` },
    { id: "license", label: "License", value: product.license },
  ];
}
