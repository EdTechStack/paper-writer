import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { clampZoom, stepZoom } from "../geometry";
import { Pager } from "../Pager";

describe("pager pill (02A/03H)", () => {
  it("changes zoom from the pill and takes a typed percentage", () => {
    const [zoom, setZoom] = createSignal(1.1);
    render(() => (
      <Pager
        variant="reader"
        page={3}
        count={19}
        onGo={() => {}}
        zoom={{
          percent: Math.round(zoom() * 100),
          onOut: () => setZoom((z) => stepZoom(z, -1)),
          onIn: () => setZoom((z) => stepZoom(z, 1)),
          onSet: (p) => setZoom(clampZoom(p / 100)),
          outLabel: "Zoom out",
          inLabel: "Zoom in",
        }}
      />
    ));
    expect(screen.getByText("110%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    expect(screen.getByText("125%")).toBeTruthy();
    // Click the value, type a percentage, ↩.
    fireEvent.click(screen.getByText("125%"));
    const field = screen.getByRole("textbox", { name: /Zoom/ }) as HTMLInputElement;
    field.value = "150 %";
    fireEvent.keyDown(field, { key: "Enter" });
    expect(screen.getByText("150%")).toBeTruthy();
    // Out of range is clamped by the owner (Reader max 200 %); Esc cancels.
    fireEvent.click(screen.getByText("150%"));
    const again = screen.getByRole("textbox", { name: /Zoom/ }) as HTMLInputElement;
    again.value = "900";
    fireEvent.keyDown(again, { key: "Enter" });
    expect(screen.getByText("200%")).toBeTruthy();
    fireEvent.click(screen.getByText("200%"));
    fireEvent.keyDown(screen.getByRole("textbox", { name: /Zoom/ }), { key: "Escape" });
    expect(screen.getByText("200%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    expect(screen.getByText("175%")).toBeTruthy();
  });

  it("steps pages and edits the page number", () => {
    const pages: number[] = [];
    render(() => <Pager variant="reader" page={3} count={19} onGo={(p) => pages.push(p)} />);
    fireEvent.click(screen.getByRole("button", { name: /Next page/ }));
    expect(pages).toEqual([4]);
    fireEvent.click(screen.getByTitle("Go to page (G)"));
    const input = screen.getByRole("textbox", { name: "Go to page" }) as HTMLInputElement;
    input.value = "12";
    fireEvent.keyDown(input, { key: "Enter" });
    expect(pages).toEqual([4, 11]);
  });
});
