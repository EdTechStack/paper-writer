import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { ToolHighlight, ToolSelect } from "~/design/icons";
import { ToolbarGroup } from "../ToolbarGroup";

describe("ToolbarGroup", () => {
  it("renders icon-only segments with names, shortcuts and pressed state", () => {
    const onClick = vi.fn();
    render(() => (
      <ToolbarGroup
        label="Reader tools"
        items={[
          { id: "select", icon: ToolSelect, label: "Select", shortcut: "V" },
          { id: "highlight", icon: ToolHighlight, label: "Highlight", on: true, onClick },
        ]}
      />
    ));
    expect(screen.getByRole("group", { name: "Reader tools" })).toBeInTheDocument();
    const select = screen.getByRole("button", { name: "Select V" });
    const highlight = screen.getByRole("button", { name: "Highlight" });
    expect(select).toHaveAttribute("aria-pressed", "false");
    expect(highlight).toHaveAttribute("aria-pressed", "true");
    expect(highlight.textContent).toBe("");
    expect(highlight.querySelector("svg")).toHaveAttribute("data-filled", "true");
    fireEvent.click(highlight);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("disables a segment without a click handler firing", () => {
    const onClick = vi.fn();
    render(() => (
      <ToolbarGroup
        label="Tools"
        items={[{ id: "select", icon: ToolSelect, label: "Select", disabled: true, onClick }]}
      />
    ));
    const button = screen.getByRole("button", { name: "Select" });
    expect(button).toBeDisabled();
    fireEvent.click(button);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("keeps the same buttons (and focus) when the caller rebuilds its items on toggle", () => {
    const [tool, setTool] = createSignal("select");
    const items = () =>
      [
        { id: "select", icon: ToolSelect, label: "Select" },
        { id: "highlight", icon: ToolHighlight, label: "Highlight" },
      ].map((i) => ({ ...i, on: tool() === i.id, onClick: () => setTool(i.id) }));
    render(() => <ToolbarGroup label="Tools" items={items()} />);
    const highlight = screen.getByRole("button", { name: "Highlight" });
    highlight.focus();
    fireEvent.click(highlight);
    expect(screen.getByRole("button", { name: "Highlight" })).toBe(highlight);
    expect(highlight).toHaveAttribute("aria-pressed", "true");
    expect(document.activeElement).toBe(highlight);
  });

  it("slides one white thumb for the active segment and keeps extra toggles filled (A6)", () => {
    render(() => (
      <ToolbarGroup
        label="Panes"
        items={[
          { id: "preview", icon: ToolSelect, label: "Preview", on: true },
          { id: "notes", icon: ToolHighlight, label: "Notes" },
          { id: "focus", icon: ToolSelect, label: "Focus", on: true },
        ]}
      />
    ));
    expect(document.querySelector('[class*="thumb"]')).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Focus" }).className).toMatch(/secondaryOn/);
    expect(screen.getByRole("button", { name: "Preview" }).className).not.toMatch(/secondaryOn/);
  });
});
