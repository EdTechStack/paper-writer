/**
 * The reader's paper note (02A) edits "Open questions" as a markdown checklist
 * (`- [ ] …` / `- [x] …`); the paper-note frontmatter keeps them as `Question[]`.
 */
import type { Question } from "~/ipc/client";

const TASK = /^\s*[-*+]\s+\[([ xX])\]\s?(.*)$/;
const BULLET = /^\s*[-*+]\s+(.*)$/;

export function questionsToMarkdown(qs: readonly Question[]): string {
  return qs.map((q) => `- [${q.done ? "x" : " "}] ${q.text}`).join("\n");
}

/** Every non-empty line is a question; task lines carry their done state. */
export function markdownToQuestions(md: string): Question[] {
  const out: Question[] = [];
  for (const line of md.split("\n")) {
    const task = TASK.exec(line);
    const text = (task ? task[2]! : (BULLET.exec(line)?.[1] ?? line)).trim();
    if (!text) continue;
    out.push({ text, done: !!task && task[1] !== " " });
  }
  return out;
}

/** Same questions (what would be saved) → no need to replace the editor text. */
export function sameQuestions(md: string, qs: readonly Question[]): boolean {
  return questionsToMarkdown(markdownToQuestions(md)) === questionsToMarkdown(qs);
}
