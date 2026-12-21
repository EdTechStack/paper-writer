/**
 * Retry policy for the PDF page images (`twpdf://`). A cold PDFium render can be slow
 * (the first page of a large paper); the request then fails while the render finishes in
 * the background. The page retries the same immutable URL with a cache-busting query so a
 * transient failure never leaves a blank page until the paper is reopened (owner review 4b #3).
 */

/** Delays before attempts 1…n; `null` = no further attempt. */
export const IMAGE_RETRY_DELAYS = [400, 900, 1600, 2800, 4500, 7000] as const;

/** Delay before the next attempt (`attempt` = number of failures so far), or `null` when exhausted. */
export function retryDelay(attempt: number): number | null {
  return IMAGE_RETRY_DELAYS[attempt] ?? null;
}

/** `url` unchanged for the first attempt, then `?r=1`, `?r=2`… (the server ignores the query). */
export function retryUrl(url: string, attempt: number): string {
  if (attempt <= 0) return url;
  return `${url}${url.includes("?") ? "&" : "?"}r=${attempt}`;
}
