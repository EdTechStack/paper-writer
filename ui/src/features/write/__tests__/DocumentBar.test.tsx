import { fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setSidebarCollapsed } from "~/shell/ui";
import { DocumentBar } from "../DocumentBar";

function renderBar(onAdd: (anchor: HTMLElement) => void = () => {}) {
  return render(() => (
    <DocumentBar
      crumb={{ prefix: "Chapter 3", title: "Retrieval Strategies" }}
      dirty={false}
      canBack
      canForward
      onBack={() => {}}
      onForward={() => {}}
      onAdd={onAdd}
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

  it("has one round 28 px Add button instead of the two text buttons", () => {
    const onAdd = vi.fn();
    setSidebarCollapsed(false);
    const { container } = renderBar(onAdd);
    const add = screen.getByRole("button", { name: "Add" });
    expect(add).toHaveAttribute("aria-haspopup", "dialog");
    expect(add).toHaveAttribute("aria-expanded", "false");
    expect(container.querySelectorAll("button")).toHaveLength(1);
    expect(screen.queryByText("New chapter")).toBeNull();
    expect(screen.queryByText("Add figure")).toBeNull();
    fireEvent.click(add);
    expect(onAdd).toHaveBeenCalledWith(add);
  });

  it("shows the pressed state and aria-expanded while the menu is open", () => {
    setSidebarCollapsed(false);
    render(() => (
      <DocumentBar
        crumb={{ prefix: "Chapter 3", title: "Retrieval Strategies" }}
        dirty
        canBack={false}
        canForward={false}
        onBack={() => {}}
        onForward={() => {}}
        onAdd={() => {}}
        addOpen
      />
    ));
    const add = screen.getByRole("button", { name: "Add" });
    expect(add).toHaveAttribute("aria-expanded", "true");
    expect(add.className).toContain("addOpen");
  });
});
