import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { motionIdle, setInstantMotion, tapMotion } from "~/design/motion";
import { Sheet } from "../Sheet";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("Sheet", () => {
  it("traps focus, closes on Escape and confirms on ⌘↩", async () => {
    const onClose = vi.fn();
    const onConfirm = vi.fn();
    render(() => (
      <>
        <button>outside</button>
        <Sheet open onClose={onClose} onConfirm={onConfirm} label="New project">
          <input aria-label="Title" />
          <button>Cancel</button>
          <button>Create</button>
        </Sheet>
      </>
    ));
    await tick();
    const dialog = screen.getByRole("dialog", { name: "New project" });
    expect(dialog).toHaveAttribute("aria-modal", "true");
    const title = screen.getByRole("textbox", { name: "Title" });
    const create = screen.getByRole("button", { name: "Create" });
    expect(document.activeElement).toBe(title);

    // Tab from the last element wraps to the first; Shift-Tab from the first wraps to the last.
    create.focus();
    fireEvent.keyDown(create, { key: "Tab" });
    expect(document.activeElement).toBe(title);
    fireEvent.keyDown(title, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(create);

    // Focus escaping the sheet is pulled back.
    screen.getByRole("button", { name: "outside", hidden: true }).focus();
    expect(dialog.contains(document.activeElement)).toBe(true);

    fireEvent.keyDown(document, { key: "Enter", metaKey: true });
    expect(onConfirm).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("restores focus to the previously focused element after closing", async () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <>
        <button onClick={() => setOpen(true)}>open</button>
        <Sheet open={open()} onClose={() => setOpen(false)} label="S">
          <button>inside</button>
        </Sheet>
      </>
    ));
    const opener = screen.getByRole("button", { name: "open" });
    opener.focus();
    fireEvent.click(opener);
    await tick();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "inside" }));
    fireEvent.keyDown(document, { key: "Escape" });
    await tick();
    expect(document.activeElement).toBe(opener);
  });

  it("announces its title through labelledBy", async () => {
    render(() => (
      <Sheet open onClose={() => {}} labelledBy="restore-title">
        <h2 id="restore-title">Restore v23</h2>
      </Sheet>
    ));
    await tick();
    expect(screen.getByRole("dialog", { name: "Restore v23" })).toBeInTheDocument();
  });

  it("re-opens from the exit animation without a jump (interruptible)", async () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <Sheet open={open()} onClose={() => setOpen(false)} label="Interrupt">
        <button>inside</button>
      </Sheet>
    ));
    setOpen(true);
    await tick();
    const dialog = screen.getByRole("dialog") as HTMLElement;
    setOpen(false);
    await tick();
    // Still mounted mid-exit; opening again continues from here instead of remounting.
    setOpen(true);
    await tick();
    expect(screen.getByRole("dialog")).toBe(dialog);
    expect((dialog.parentElement as HTMLElement).style.opacity).toBe("1");
  });

  it("restores pointer events and ends fully visible when reopened during the exit", async () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <Sheet open={open()} onClose={() => setOpen(false)} label="Reopen">
        <button>inside</button>
      </Sheet>
    ));
    setOpen(true);
    await tick();
    await motionIdle();
    setOpen(false);
    await tick();
    const layer = document.querySelector("[data-overlay-layer]") as HTMLElement;
    const dialog = screen.getByRole("dialog") as HTMLElement;
    expect(layer.style.pointerEvents).toBe("none");

    setOpen(true);
    await tick();
    expect(layer.style.pointerEvents).toBe("");
    await motionIdle();
    expect(layer.style.opacity).toBe("1");
    expect(dialog.style.opacity).toBe("1");
    expect(dialog.style.transform === "" || dialog.style.transform === "none").toBe(true);
  });

  it("leaves no layer behind when a second sheet opens during the first one's exit", async () => {
    const [first, setFirst] = createSignal(false);
    const [second, setSecond] = createSignal(false);
    render(() => (
      <>
        <Sheet open={first()} onClose={() => setFirst(false)} label="First">
          <button>base</button>
        </Sheet>
        <Sheet open={second()} onClose={() => setSecond(false)} label="Second">
          <button>top</button>
        </Sheet>
      </>
    ));
    setFirst(true);
    await tick();
    await motionIdle();
    setFirst(false);
    await tick();
    setSecond(true);
    await tick();
    await motionIdle();
    setSecond(false);
    await tick();
    await motionIdle();
    expect(document.querySelectorAll("[data-overlay-layer]")).toHaveLength(0);
  }, 10000);

  it("stays below the second sheet when it reopens during its exit", async () => {
    const [first, setFirst] = createSignal(false);
    const [second, setSecond] = createSignal(false);
    render(() => (
      <>
        <Sheet open={first()} onClose={() => setFirst(false)} label="First">
          <button>base</button>
        </Sheet>
        <Sheet open={second()} onClose={() => setSecond(false)} label="Second">
          <button>top</button>
        </Sheet>
      </>
    ));
    setFirst(true);
    await tick();
    await motionIdle();
    setFirst(false);
    await tick();
    setSecond(true);
    await tick();
    setFirst(true);
    await tick();
    await motionIdle();
    const opacity = (name: string) => Number((screen.getByRole("dialog", { name }) as HTMLElement).style.opacity);
    expect(opacity("Second")).toBe(1);
    expect(opacity("First")).toBeCloseTo(0.82);
  }, 10000);

  it("scales and dims the parent when a second sheet stacks on top (A10)", async () => {
    const [first, setFirst] = createSignal(true);
    const [second, setSecond] = createSignal(false);
    const taps: Array<Record<string, unknown>> = [];
    setInstantMotion(true);
    render(() => (
      <>
        <Sheet open={first()} onClose={() => setFirst(false)} label="Export">
          <button>base</button>
        </Sheet>
        <Sheet open={second()} onClose={() => setSecond(false)} label="Advanced">
          <button>top</button>
        </Sheet>
      </>
    ));
    await tick();
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    try {
      setSecond(true);
      await tick();
      await tick();
      expect(taps.some((to) => to.scale === 0.98)).toBe(true);
      taps.length = 0;
      setSecond(false);
      await tick();
      await tick();
      expect(taps.some((to) => to.scale === 1)).toBe(true);
    } finally {
      tapMotion(null);
      setInstantMotion(false);
    }
  });
});
