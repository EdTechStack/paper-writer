import { render, screen } from "@solidjs/testing-library";
import { afterEach } from "vitest";
import { setSidebarCollapsed } from "~/shell/ui";
import { DocumentBar } from "../DocumentBar";

function renderBar() {
  return render(() => (
    <DocumentBar
      crumb={{ prefix: "Chapter 3", title: "Retrieval Strategies" }}
      dirty={false}
      canBack
      canForward
      onBack={() => {}}
      onForward={() => {}}
      onNewChapter={() => {}}
      newChapterLabel="New chapter"
      onAddFigure={() => {}}
      figureEnabled
    />
  ));
}

describe("Document bar", () => {
  afterEach(() => setSidebarCollapsed(false));

  it("hides file history arrows while the sidebar is open", () => {
    setSidebarCollapsed(false);
    renderBar();
    expect(screen.queryByRole("button", { name: "Back to previous file" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Forward to next file" })).toBeNull();
  });

  it("shows file history arrows while the sidebar is collapsed", () => {
    setSidebarCollapsed(true);
    renderBar();
    expect(screen.getByRole("button", { name: "Back to previous file" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Forward to next file" })).toBeInTheDocument();
  });
});
