import { describe, expect, it } from "vitest";
import { markdownToQuestions, questionsToMarkdown, sameQuestions } from "../paperNoteModel";

describe("paper note questions as a checklist", () => {
  it("round-trips questions through markdown", () => {
    const qs = [
      { text: "Does Lattice-Token help on multi-hop QA?", done: false },
      { text: "Compare against Tessera’s critique step", done: true },
    ];
    const md = questionsToMarkdown(qs);
    expect(md).toBe("- [ ] Does Lattice-Token help on multi-hop QA?\n- [x] Compare against Tessera’s critique step");
    expect(markdownToQuestions(md)).toEqual(qs);
  });

  it("treats plain lines and bullets as open questions and drops empty items", () => {
    expect(markdownToQuestions("Why @abernathy2020selecting?\n- bullet\n- [ ] \n\n* [X] done")).toEqual([
      { text: "Why @abernathy2020selecting?", done: false },
      { text: "bullet", done: false },
      { text: "done", done: true },
    ]);
  });

  it("knows when typed text already matches the stored questions", () => {
    expect(sameQuestions("- [ ] a\n- [ ] ", [{ text: "a", done: false }])).toBe(true);
    expect(sameQuestions("- [x] a", [{ text: "a", done: false }])).toBe(false);
  });
});
