/**
 * One-click citation fixes (08A STATUS / inspector, 08B "Fetch from Crossref"):
 * thin wrappers over `citations_fix` with the result toast. Rust rewrites the
 * manuscript (FixKey: one undoable edit per file, open editors get `doc://patched`)
 * and emits `library://changed`, which refreshes the view.
 */
import { toast } from "~/components";
import { editorNav } from "~/features/write/seams";
import { call, commands, type CitationFix, type FixKind } from "~/ipc/client";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { bumpCitations } from "./store";

async function run(projectId: string, key: string, fix: CitationFix, ok: string, meta?: string): Promise<boolean> {
  const r = await call(commands.citationsFix(projectId, key, fix));
  if (!r.ok) {
    toast.show({ title: "Couldn't fix the reference", meta: r.error.message, tone: "error" });
    return false;
  }
  bumpCitations(projectId);
  toast.show({ title: ok, meta });
  return true;
}

/** "Did you mean dagnino2023fewshot?" → replace `@<key>` with `@<to>` everywhere in the manuscript. */
export function applyFixKey(projectId: string, key: string, to: string) {
  return run(projectId, key, { kind: "fix-key", to }, `Changed @${key} to @${to}`, `Updated in the manuscript · ${KEY_LABELS.undo} in the editor undoes it`);
}

export function fetchFromCrossref(projectId: string, key: string) {
  return run(projectId, key, { kind: "fetch-crossref" }, "Filled in from Crossref", `@${key}`);
}

export function addToLibrary(projectId: string, key: string) {
  return run(projectId, key, { kind: "add-to-library" }, "Added to the Library", `@${key}`);
}

export function mergeInto(projectId: string, key: string, into: string) {
  return run(projectId, key, { kind: "merge", into }, `Merged into @${into}`);
}

export const FIX_LABEL: Record<FixKind, string> = {
  "fetch-crossref": "Fetch from Crossref",
  "fix-key": "Fix key",
  merge: "Merge",
  "add-to-library": "Add to Library",
};

/** Jump to a citation in the editor (USED IN chip / list row). Lines are 1-based in DTOs. */
export function openUsage(u: { file: string; line: number }) {
  void editorNav.open({ path: u.file, line: Math.max(0, u.line - 1), flash: true, center: true });
}
