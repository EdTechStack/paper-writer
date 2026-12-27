/**
 * Contract between features that open the New Project sheet (00C) and the sheet
 * itself (owned by `features/projects`). Onboarding 11G ("Create my project"),
 * the templates gallery (00D) and the ⌘⇧N action all go through here.
 */
import { createSignal } from "solid-js";
import type { EngineKind, GithubBinding, ProjectKind } from "~/ipc/client";
import { dispatch } from "~/shell/actions";

export type NewProjectPrefill = {
  title?: string;
  kind?: ProjectKind;
  engine?: EngineKind;
  templateId?: string;
  templateVariant?: string | null;
  /** Repo prepared during onboarding 11F that the first project binds to. */
  github?: GithubBinding | null;
  /** Where the prefill came from ("Templates", "Onboarding"); shown at the top of step 2. */
  source?: string;
};

const [pending, setPending] = createSignal<NewProjectPrefill | null>(null);

/** Open the New Project sheet, optionally prefilled. */
export function openNewProject(prefill?: NewProjectPrefill) {
  setPending(prefill ?? null);
  dispatch("project.new");
}

/** Called by the sheet when it opens: returns and clears the pending prefill. */
export function takeNewProjectPrefill(): NewProjectPrefill | null {
  const p = pending();
  setPending(null);
  return p;
}
