import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { SplitHandle } from "../SplitHandle";

describe("split handle", () => {
  it("is keyboard operable (a11y) and moves 16 px per arrow key", () => {
    const committed: number[] = [];
    const [width] = createSignal(610);
    render(() => (
      <SplitHandle target={() => document.body} available={() => 1240} width={width} onCommit={(w) => committed.push(w)} onReset={() => {}} />
    ));
    const handle = screen.getByRole("separator", { name: "Resize editor and preview" });
    expect(handle).toHaveAttribute("tabindex", "0");
    expect(handle).toHaveAttribute("aria-valuenow", "610");
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    fireEvent.keyDown(handle, { key: "ArrowLeft", shiftKey: true });
    expect(committed[0]).toBe(626);
    expect(committed[1]).toBe(562);
  });
});
