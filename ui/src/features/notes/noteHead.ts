/**
 * The head of an opened note (03D window, 03J pane): eyebrow "PAPER NOTE ·
 * LINKED TO LINE 24" and meta "Abernathy et al. · NeurIPS 2020 · p. 4 · edited 2
 * days ago" (the `@key` is rendered before it by the host).
 */
import { createResource, type Accessor } from "solid-js";
import { call, commands, type NoteDetail } from "~/ipc/client";
import { now } from "~/shell/stores";
import { editedLabel, KIND_LABEL, pageLabel } from "./model";

export function createNoteHead(detail: Accessor<NoteDetail | null>, file: Accessor<string | null>) {
  const [paper] = createResource(
    () => {
      const x = detail();
      const p = x?.item.paper;
      return p ? { pid: x.item.project_id, key: p.citekey } : false;
    },
    async ({ pid, key }) => {
      const r = await call(commands.libraryPaper(pid, key));
      return r.ok ? r.data : null;
    },
  );

  const anchorLine = () => {
    const a = detail()?.item.anchor;
    return a && !a.lost && a.file === file() ? a.line : null;
  };
  const eyebrow = () => {
    const x = detail();
    if (!x) return "";
    const line = anchorLine();
    return line ? `${KIND_LABEL[x.item.kind]} · Linked to line ${line}` : KIND_LABEL[x.item.kind];
  };
  const meta = () => {
    const x = detail();
    if (!x) return "";
    const parts: string[] = [];
    const p = x.item.paper;
    if (p) {
      parts.push(p.short.replace(/\s*\d{4}[a-z]?$/, ""));
      const row = paper()?.row;
      const venue = [row?.venue, row?.year].filter(Boolean).join(" ");
      if (venue) parts.push(venue);
      const page = pageLabel(p.page);
      if (page) parts.push(page);
    }
    parts.push(editedLabel(x.item.updated, now()));
    return parts.join(" · ");
  };
  return { anchorLine, eyebrow, meta, loading: () => paper.loading };
}
