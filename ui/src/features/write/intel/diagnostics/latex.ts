/**
 * LaTeX diagnostics from the build host arrive as one TeX sentence. The 03M
 * card needs two lines and a Retry when the package can be installed after the
 * connection comes back. Pure; `DiagnosticsFeed` applies it to `.tex` errors.
 */
import type { Text } from "@codemirror/state";
import type { DiagnosticDto } from "~/ipc/client";

export type PackageNeed = {
  name: string;
  /** "Connect to the internet to install it." (managed TeX, retry-able). */
  offline: boolean;
};

/** `Package siunitx is needed. …` → the package name and why it is blocked. */
export function packageNeed(d: Pick<DiagnosticDto, "title" | "body" | "message">): PackageNeed | null {
  const text = `${d.title}\n${d.body ?? ""}\n${d.message}`;
  const m = /Package ([^\s.]+) is needed\./.exec(text);
  if (!m) return null;
  return { name: m[1]!, offline: /Connect to the internet to install it\./.test(text) };
}

/** Design copy: title "Package X is needed", body "Connect to the internet to install it." */
export function presentLatexDiagnostic(d: DiagnosticDto): DiagnosticDto {
  const need = packageNeed(d);
  if (need) {
    return {
      ...d,
      title: `Package ${need.name} is needed`,
      body: need.offline
        ? "Connect to the internet to install it."
        : `Install it in your own TeX installation (tlmgr install ${need.name}).`,
    };
  }
  // The humanizer puts the suggestion in the title; 03E-tex shows it on the
  // second line (the quick fix also fills `body`/`suggestion`).
  const unknown = /^(.*is not a known command)\. Did you mean .*\?$/.exec(d.title);
  return unknown ? { ...d, title: unknown[1]! } : d;
}

/**
 * TeX logs give line/column; when the backend has no byte span yet, place the
 * diagnostic on that line so the card can open under the cursor. Only the file
 * in this editor is mapped.
 */
export function withDocPositions(d: DiagnosticDto, doc: Text): DiagnosticDto {
  if (d.from !== 0 || d.to !== 0 || d.line <= 0 || d.line > doc.lines) return d;
  const line = doc.line(d.line);
  const offset = Math.min(line.to, line.from + Math.max(0, d.col - 1));
  return { ...d, from: offset, to: offset };
}
