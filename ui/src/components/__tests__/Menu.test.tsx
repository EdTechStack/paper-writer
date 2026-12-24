import { fireEvent, render } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Menu, type MenuEntry } from "../Menu";

const ITEMS: MenuEntry[] = [
  { id: "file", label: "File", submenu: [{ id: "new", label: "New" }, { id: "open", label: "Open" }] },
  { id: "edit", label: "Edit", submenu: [{ id: "undo", label: "Undo" }] },
];

describe("Menu submenus", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  const setup = () => {
    const onSelect = vi.fn();
    const view = render(() => <Menu items={ITEMS} label="App" onSelect={onSelect} />);
    const root = view.getByRole("menu", { name: "App" });
    root.focus();
    const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
    return { ...view, onSelect, root, key };
  };

  it("opens with →, picks with ↩ and returns with ←", () => {
    const { key, onSelect, queryByText, root } = setup();
    key("ArrowRight");
    expect(queryByText("Open")).toBeTruthy();
    expect(document.activeElement).not.toBe(root);
    key("ArrowLeft");
    expect(queryByText("Open")).toBeNull();
    expect(document.activeElement).toBe(root);
    key("ArrowRight");
    key("ArrowDown");
    key("Enter");
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("open");
  });

  it("opens on hover after a short rest, not while passing over", () => {
    const { getByText, queryByText } = setup();
    fireEvent.pointerMove(getByText("File"));
    vi.advanceTimersByTime(60);
    fireEvent.pointerMove(getByText("Edit"));
    vi.advanceTimersByTime(119);
    expect(queryByText("New")).toBeNull();
    expect(queryByText("Undo")).toBeNull();
    vi.advanceTimersByTime(1);
    expect(queryByText("Undo")).toBeTruthy();
  });

  it("still opens the next submenu after a short slip and back", () => {
    const { getByText, queryByText } = setup();
    fireEvent.pointerMove(getByText("File"));
    vi.advanceTimersByTime(120);
    expect(queryByText("New")).toBeTruthy();
    fireEvent.pointerMove(getByText("Edit"));
    vi.advanceTimersByTime(60);
    fireEvent.pointerMove(getByText("File"));
    vi.advanceTimersByTime(200);
    expect(queryByText("New")).toBeTruthy();
    fireEvent.pointerMove(getByText("Edit"));
    vi.advanceTimersByTime(120);
    expect(queryByText("Undo")).toBeTruthy();
  });
});
