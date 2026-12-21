import { describe, expect, it } from "vitest";
import { atCiteQuery, citationCommandAt, latexProseAt } from "../context";

describe("LaTeX @ context", () => {
  it("finds the typed key", () => {
    expect(atCiteQuery("as shown @asa")).toBe("asa");
    expect(atCiteQuery("mail me at name@host")).toBeNull();
    expect(atCiteQuery("plain prose")).toBeNull();
  });

  it("is prose only: comments, math, \\verb and verbatim do not count", () => {
    expect(latexProseAt("Prose with @asa", 14)).toBe(true);
    expect(latexProseAt("% a comment @asa", 16)).toBe(false);
    expect(latexProseAt("a 100\\% done @asa", 17)).toBe(true);
    expect(latexProseAt("$x @asa$", 6)).toBe(false);
    expect(latexProseAt("display \\[ x @asa \\]", 15)).toBe(false);
    expect(latexProseAt("inline \\(x @asa\\)", 14)).toBe(false);
    expect(latexProseAt("\\verb|@asa|", 9)).toBe(false);
    expect(latexProseAt("\\begin{verbatim}\n@asa\n\\end{verbatim}", 20)).toBe(false);
    expect(latexProseAt("\\begin{verbatim}\n@asa\n\\end{verbatim}\nprose @x", 38)).toBe(true);
  });
});

describe("citation command context", () => {
  it("completes keys inside \\autocite and its long form", () => {
    expect(citationCommandAt("\\autocite{asa")).toEqual({ command: "autocite", from: 10, query: "asa" });
    expect(citationCommandAt("\\autocite[p.~3]{a,b")).toEqual({ command: "autocite", from: 18, query: "b" });
    expect(citationCommandAt("\\citep*{x")).toEqual({ command: "citep*", from: 8, query: "x" });
    expect(citationCommandAt("plain prose")).toBeNull();
    expect(citationCommandAt("\\autocite{closed}")).toBeNull();
  });
});
