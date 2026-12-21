export const DEFAULT_WIDTH: number;
export const DEFAULT_HEIGHT: number;

export type SnapTarget = {
  raw: string;
  kind: "page" | "section";
  path: string;
  section: string | null;
  scroll: number | null;
  legacyScroll?: number;
};

export type SnapOptions = {
  width: number;
  height: number;
  scale: number;
  full: boolean;
  viewport: boolean;
};

export function parseSnapArgs(
  argv: string[],
  env?: Record<string, string | undefined>,
): { options: SnapOptions; targets: SnapTarget[] };

export function snapName(target: SnapTarget): string;
export function snapSuffix(options: SnapOptions): string;
