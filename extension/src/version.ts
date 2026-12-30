export interface ManifestVersionInfo {
  version?: string;
  version_name?: string;
}

/** The extension's own version: `version_name` when present (prereleases), else `version`. */
export function manifestVersion(manifest: ManifestVersionInfo | undefined | null): string {
  const name = manifest?.version_name;
  if (typeof name === "string" && name.trim()) return name.trim();
  const version = manifest?.version;
  if (typeof version === "string" && version.trim()) return version.trim();
  return "0.0.0";
}
