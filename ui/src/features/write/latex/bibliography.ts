/**
 * Bibliography package of a LaTeX project (D5), read once from the main file's
 * preamble. The engine offers no field for it, so the same document model the
 * editor uses provides the text; the result is cached per project.
 */
import { bibliographyPackage, type BibPackage } from "~/features/research/format";
import { acquireDoc, releaseDoc } from "../docs";
import { writeSession } from "../session";

const cache = new Map<string, Promise<BibPackage>>();
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

async function detect(projectId: string): Promise<BibPackage> {
  const session = writeSession(projectId);
  // `write_open` may still be in flight when the first `@` is typed.
  for (let i = 0; i < 40 && !session.info() && !session.error(); i++) await sleep(50);
  const main = session.info()?.main;
  if (!main || !main.endsWith(".tex")) return "none";
  const doc = acquireDoc(projectId, main);
  try {
    await doc.ready;
    const text = doc.sync()?.localText().toString();
    return text ? bibliographyPackage(text) : "none";
  } finally {
    releaseDoc(doc);
  }
}

/** Cached `biblatex` / `natbib` / `none` for the project. */
export function bibliographyFor(projectId: string): Promise<BibPackage> {
  let p = cache.get(projectId);
  if (!p) {
    p = detect(projectId).catch(() => "none" as BibPackage);
    cache.set(projectId, p);
  }
  return p;
}

/** Tests and project settings changes: forget the detected package. */
export function clearBibliography(projectId?: string) {
  if (projectId) cache.delete(projectId);
  else cache.clear();
}
