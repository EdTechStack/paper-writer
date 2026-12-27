import { describe, expect, it } from "vitest";
import type { DiagnosticDto } from "~/ipc/client";
import { isFieldWarning, warningSummary } from "../diagnostics/summary";

function diag(over: Partial<DiagnosticDto>): DiagnosticDto {
  return {
    id: "d",
    severity: "warning",
    title: "3 letters can't be printed",
    body: null,
    suggestion: null,
    message: "Missing letters: 3 letters (王小明)",
    hints: [],
    path: "main.typ",
    from: 0,
    to: 3,
    line: 9,
    col: 1,
    fixes: [],
    meta: null,
    note: null,
    ...over,
  };
}

const field = (name: string, line: number) =>
  diag({ id: `f-${line}`, title: `Fill in: ${name}`, message: `Fill in: ${name}`, line });

describe("warning summary (one counting function for the status pill)", () => {
  it("only empty fields → '2 fields to fill'", () => {
    const s = warningSummary([field("Name", 9), field("Service period", 10)]);
    expect(s).toMatchObject({ total: 2, fields: 2, other: 0, fieldOnly: true, replacesCompiled: false });
    expect(s.label).toBe("2 fields to fill");
    expect(warningSummary([field("Name", 9)]).label).toBe("1 field to fill");
  });

  it("any other warning → '2 warnings · line 9' (lowest line)", () => {
    const s = warningSummary([field("Service period", 10), diag({ line: 9 })]);
    expect(s).toMatchObject({ total: 2, fields: 1, other: 1, fieldOnly: false, line: 9, replacesCompiled: true });
    expect(s.label).toBe("2 warnings · line 9");
  });

  it("same name twice counts as two warnings", () => {
    expect(warningSummary([field("Name", 9), field("Name", 12)]).label).toBe("2 fields to fill");
  });

  it("no warnings → no pill summary; field warnings are recognised by title or message", () => {
    expect(warningSummary([]).total).toBe(0);
    expect(isFieldWarning(field("Name", 9))).toBe(true);
    expect(isFieldWarning(diag({}))).toBe(false);
    expect(isFieldWarning({ ...diag({}), severity: "error", title: "Fill in: x" })).toBe(false);
  });
});
