import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { SegmentedControl } from "../SegmentedControl";

function Harness(props: { onChange?: (v: string) => void }) {
  const [v, setV] = createSignal<"recent" | "due" | "az" | "overleaf">("recent");
  return (
    <SegmentedControl
      label="Sort"
      value={v()}
      onChange={(x) => {
        setV(x);
        props.onChange?.(x);
      }}
      options={[
        { value: "recent", label: "Recent" },
        { value: "due", label: "Due date" },
        { value: "az", label: "A–Z" },
        { value: "overleaf", label: "Overleaf", comingSoon: true },
      ]}
    />
  );
}

describe("SegmentedControl", () => {
  it("exposes a radiogroup with one checked, focusable radio", () => {
    render(() => <Harness />);
    expect(screen.getByRole("radiogroup", { name: "Sort" })).toBeInTheDocument();
    const radios = screen.getAllByRole("radio");
    expect(radios).toHaveLength(4);
    expect(radios[0]).toHaveAttribute("aria-checked", "true");
    expect(radios[0]).toHaveAttribute("tabindex", "0");
    expect(radios[1]).toHaveAttribute("tabindex", "-1");
  });

  it("moves the selection with arrow keys, Home and End (skipping coming-soon segments)", () => {
    const changes: string[] = [];
    render(() => <Harness onChange={(v) => changes.push(v)} />);
    const group = screen.getByRole("radiogroup");
    fireEvent.keyDown(group, { key: "ArrowRight" });
    expect(screen.getByRole("radio", { name: "Due date" })).toHaveAttribute("aria-checked", "true");
    expect(document.activeElement).toBe(screen.getByRole("radio", { name: "Due date" }));
    fireEvent.keyDown(group, { key: "End" });
    expect(screen.getByRole("radio", { name: "A–Z" })).toHaveAttribute("aria-checked", "true");
    fireEvent.keyDown(group, { key: "ArrowRight" }); // Overleaf is coming soon: stays on A–Z
    expect(screen.getByRole("radio", { name: "A–Z" })).toHaveAttribute("aria-checked", "true");
    fireEvent.keyDown(group, { key: "Home" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    expect(screen.getByRole("radio", { name: "Recent" })).toHaveAttribute("aria-checked", "true");
    expect(changes).toEqual(["due", "az", "recent"]);
  });

  it("selects on click but ignores coming-soon segments", () => {
    render(() => <Harness />);
    fireEvent.click(screen.getByRole("radio", { name: /Overleaf/ }));
    expect(screen.getByRole("radio", { name: "Recent" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("radio", { name: "A–Z" }));
    expect(screen.getByRole("radio", { name: "A–Z" })).toHaveAttribute("aria-checked", "true");
  });
});
