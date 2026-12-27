/**
 * One place that counts warnings for the status pill and the problem list.
 * Empty block fields ("Fill in: …") are counted apart: when they are the only
 * warnings the pill says "2 fields to fill"; any other warning wins and shows
 * "2 warnings · line 9".
 */
import type { DiagnosticDto } from "~/ipc/client";
import { t, tn } from "~/i18n";

type WarnLike = Pick<DiagnosticDto, "severity" | "title" | "message">;

/** A project warning for an empty block field (`Fill in: Name`). */
export function isFieldWarning(d: WarnLike): boolean {
  return d.severity === "warning" && (d.title.startsWith("Fill in: ") || d.message.startsWith("Fill in: "));
}

export type WarningSummary = {
  /** All warnings (compiler and project). */
  total: number;
  /** Empty-field warnings. */
  fields: number;
  /** Every other warning. */
  other: number;
  /** Only empty fields are showing. */
  fieldOnly: boolean;
  /** Smallest warning line, if any warning has one. */
  line: number | null;
  /** Pill text: "2 fields to fill" · "2 warnings · line 9" · "2 warnings". */
  label: string;
  /** With other warnings the amber summary replaces the green "Compiled" state. */
  replacesCompiled: boolean;
};

/**
 * Count warnings and build the shared pill label. `fallbackTotal` is
 * `CompileEvent.warnings` for a compile whose diagnostics list is thinner
 * (older engines); the diagnostics themselves are always preferred.
 */
export function warningSummary(
  diagnostics: readonly DiagnosticDto[],
  fallbackTotal = 0,
): WarningSummary {
  const warnings = diagnostics.filter((d) => d.severity === "warning");
  const fields = warnings.filter(isFieldWarning).length;
  const other = warnings.length - fields;
  const total = Math.max(warnings.length, fallbackTotal);
  const lines = warnings.map((d) => d.line).filter((line) => line > 0);
  const line = lines.length ? Math.min(...lines) : null;
  const fieldOnly = total > 0 && other === 0 && fields > 0;
  const label = fieldOnly
    ? tn("write.status.fieldsToFill", total)
    : total > 0 && line !== null
      ? `${tn("write.status.warnings", total)} · ${t("write.status.line", { line })}`
      : tn("write.status.warnings", total);
  return { total, fields, other, fieldOnly, line, label, replacesCompiled: total > 0 && other > 0 };
}
