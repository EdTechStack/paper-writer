import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fireEvent, render, screen } from "@solidjs/testing-library";
import { ReaderToolGroup } from "../ReaderView";

const ROOT = join(process.cwd(), "src/features/reader");

describe("reader toolbar (05a rule 8)", () => {
  it("renders the tools icon-only with an aria-label each", () => {
    const picked: string[] = [];
    render(() => <ReaderToolGroup tool="highlight" onChange={(t) => picked.push(t)} />);
    const tools = ["Select", "Highlight", "Comment", "Draw"].map((name) => screen.getByRole("button", { name }));
    expect(tools).toHaveLength(4);
    expect(tools.every((b) => b.textContent === "")).toBe(true);
    expect(screen.getByRole("button", { name: "Highlight" }).getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Draw" }));
    expect(picked).toEqual(["area"]);
  });

  it("has no open-papers stepper in the toolbar", () => {
    const source = readFileSync(join(ROOT, "ReaderView.tsx"), "utf8");
    expect(source).not.toContain("OpenPapersStepper");
    expect(source).not.toContain("s.stepper");
    expect(readFileSync(join(ROOT, "OpenPapers.tsx"), "utf8")).not.toContain("OpenPapersStepper");
  });
});
