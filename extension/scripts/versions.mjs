/**
 * Chrome only accepts 1 to 4 numbers in manifest `version`. Keep the full app version in
 * `version_name` (always written) so prereleases such as 0.11.0-rc.1 still compare correctly.
 */
export function manifestVersions(version) {
  const full = String(version).trim();
  const base = full.split(/[-+]/, 1)[0] ?? "";
  if (!/^\d+(?:\.\d+){0,3}$/.test(base)) {
    throw new Error(`App version '${full}' is not a Chrome version (1 to 4 numbers before - or +)`);
  }
  for (const part of base.split(".")) {
    const number = Number(part);
    if (!Number.isSafeInteger(number) || number < 0 || number > 65535) {
      throw new Error(`App version '${full}' has a number outside Chrome's 0..65535 range`);
    }
  }
  return { version: base, version_name: full };
}
