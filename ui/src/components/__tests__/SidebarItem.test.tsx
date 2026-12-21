import { fireEvent, render, screen } from "@solidjs/testing-library";
import { CollectionRow, OutlineRow, SidebarItem } from "../SidebarItem";

describe("navigation rows", () => {
  it("marks the current sidebar item as the page and exposes its shortcut", () => {
    render(() => <SidebarItem id="project:library" label="Library" selected shortcut="⌘1" count={128} />);
    const row = screen.getByRole("button", { name: /Library/ });
    expect(row).toHaveAttribute("aria-current", "page");
    expect(row).toHaveAttribute("aria-keyshortcuts", "⌘1");
    expect(row).toHaveAttribute("data-nav-id", "project:library");
  });

  it("does not mark other rows as current", () => {
    render(() => <SidebarItem id="project:notes" label="Notes" />);
    expect(screen.getByRole("button", { name: /Notes/ })).not.toHaveAttribute("aria-current");
  });

  it("announces a coming-soon row as disabled", () => {
    render(() => <SidebarItem id="project:latex" label="LaTeX" comingSoon />);
    expect(screen.getByRole("button", { name: /LaTeX/ })).toHaveAttribute("aria-disabled", "true");
  });

  it("exposes collection rows as pressed/unpressed buttons", () => {
    const onSelect = vi.fn();
    render(() => <CollectionRow id="retrieval" label="Retrieval" color="#2f6beb" selected onSelect={onSelect} count={12} />);
    const row = screen.getByRole("button", { name: /Retrieval/ });
    expect(row).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(row);
    expect(onSelect).toHaveBeenCalledTimes(1);
  });

  it("marks the current outline chapter with aria-current=location", () => {
    render(() => (
      <OutlineRow chapter={{ number: 3, title: "Retrieval Strategies", current: true, done: false, progress: 0.61 }} />
    ));
    const row = screen.getByRole("button", { name: /Retrieval Strategies/ });
    expect(row).toHaveAttribute("aria-current", "location");
  });
});
