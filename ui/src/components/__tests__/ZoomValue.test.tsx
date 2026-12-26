import { fireEvent, render, screen } from "@solidjs/testing-library";
import { parsePercent, ZoomValue } from "../ZoomValue";

describe("ZoomValue (pager zoom %)", () => {
  it("reads typed percentages", () => {
    expect(parsePercent("150")).toBe(150);
    expect(parsePercent(" 87,5 % ")).toBe(87.5);
    expect(parsePercent("150%%")).toBe(150);
    expect(parsePercent("%120%%")).toBe(120);
    expect(parsePercent("abc")).toBeNull();
    expect(parsePercent("0")).toBeNull();
    expect(parsePercent("-20")).toBeNull();
  });

  it("turns into a field on click; ↩ applies, Esc and garbage do nothing", () => {
    const set: number[] = [];
    render(() => <ZoomValue percent={110} label="Zoom" onSet={(p) => set.push(p)} />);
    fireEvent.click(screen.getByText("110%"));
    const field = screen.getByRole("textbox", { name: "Zoom" }) as HTMLInputElement;
    expect(field.value).toBe("110");
    field.value = "abc";
    fireEvent.keyDown(field, { key: "Enter" });
    expect(set).toEqual([]);
    fireEvent.click(screen.getByText("110%"));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Zoom" }), { key: "Escape" });
    expect(set).toEqual([]);
    fireEvent.click(screen.getByText("110%"));
    const again = screen.getByRole("textbox", { name: "Zoom" }) as HTMLInputElement;
    again.value = "175";
    fireEvent.keyDown(again, { key: "Enter" });
    expect(set).toEqual([175]);
  });
});
