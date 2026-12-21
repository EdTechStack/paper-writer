import type { PlatformId } from "~/data/platforms";

/**
 * Screen rectangles for the three laptops, in the 1200 × 967 laptop image box
 * (CSS px, x/y from the image's top-left). The screen layer is placed with these
 * so the same app frame fits every laptop.
 */
export type ScreenRect = { left: number; top: number; width: number; height: number };

export const LAPTOP_BOX = { width: 1200, height: 967 } as const;

/** MacBook Pro (a2UUG): exact values from hero.jsx (stage top 62.5 + image offset -150 = 212.5). */
const macScreen: ScreenRect = { left: 186.501, top: 212.5, width: 827, height: 500.5 };

/**
 * Windows (a2WB2) and Linux (a2WB6) are 1120 × 895 source images; display bounds were
 * measured from the bezel→screen luminance edge (mid-row/column scans) and scaled to 1200 × 967.
 */
export const screenSources = {
  windows: {
    image: { width: 1120, height: 895 },
    pixels: { left: 177.5, top: 196.5, width: 764.5, height: 447 },
  },
  linux: {
    image: { width: 1120, height: 895 },
    pixels: { left: 174.5, top: 195.5, width: 770, height: 434.5 },
  },
} as const;

/** Scale a pixel rectangle measured on a source image into the 1200 × 967 laptop box. */
export function scaleRect(
  pixels: { left: number; top: number; width: number; height: number },
  image: { width: number; height: number },
): ScreenRect {
  const sx = LAPTOP_BOX.width / image.width;
  const sy = LAPTOP_BOX.height / image.height;
  const round = (n: number) => Math.round(n * 1000) / 1000;
  return {
    left: round(pixels.left * sx),
    top: round(pixels.top * sy),
    width: round(pixels.width * sx),
    height: round(pixels.height * sy),
  };
}

export const screenRects: Record<PlatformId, ScreenRect> = {
  mac: macScreen,
  windows: scaleRect(screenSources.windows.pixels, screenSources.windows.image),
  linux: scaleRect(screenSources.linux.pixels, screenSources.linux.image),
};
