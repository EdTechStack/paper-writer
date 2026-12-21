import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { Toggle } from "../Toggle";

describe("Toggle", () => {
  it("is a switch that flips on click and reports aria-checked", () => {
    const [on, setOn] = createSignal(false);
    render(() => <Toggle label="Back up automatically" checked={on()} onChange={setOn} />);
    const sw = screen.getByRole("switch", { name: "Back up automatically" });
    expect(sw).toHaveAttribute("aria-checked", "false");
    fireEvent.click(sw);
    // Reading the signal in an assertion (outside a tracked scope) is intended here.
    // eslint-disable-next-line solid/reactivity
    expect(on()).toBe(true);
    expect(sw).toHaveAttribute("aria-checked", "true");
  });

  it("does nothing when disabled", () => {
    const onChange = vi.fn();
    render(() => <Toggle label="x" checked disabled onChange={onChange} />);
    fireEvent.click(screen.getByRole("switch"));
    expect(onChange).not.toHaveBeenCalled();
  });

  it("is a native button, so Space/Enter activate it via click", () => {
    const onChange = vi.fn();
    render(() => <Toggle label="x" checked={false} onChange={onChange} />);
    const sw = screen.getByRole("switch");
    expect(sw.tagName).toBe("BUTTON");
    expect(sw).toHaveAttribute("type", "button");
  });
});
