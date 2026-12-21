import { render } from "@solidjs/testing-library";
import { batch, createSignal } from "solid-js";
import { setInstantMotion, setReducedMotionOverride } from "~/design/motion";
import { TypeOut, typeOutStep } from "../TypeOut";

const visible = (root: HTMLElement) => {
  // Visible part = the text without the invisible (opacity 0) rest.
  const copy = root.cloneNode(true) as HTMLElement;
  for (const el of Array.from(copy.querySelectorAll<HTMLElement>("span"))) if (el.style.opacity === "0") el.remove();
  return copy.textContent ?? "";
};
const frames = (n: number) => new Promise((r) => setTimeout(r, n * 25));

describe("TypeOut (header subtitles)", () => {
  afterEach(() => {
    setInstantMotion(false);
    setReducedMotionOverride(null);
  });

  it("waits for the text, then types it out; the whole text is always in the DOM", async () => {
    const [text, setText] = createSignal("");
    const { container } = render(() => <TypeOut text={text()} />);
    expect(container.textContent).toBe("");
    setText("46 notes");
    await frames(1);
    expect(container.textContent).toBe("46 notes");
    expect(visible(container).length).toBeLessThan(8);
    await frames(12);
    expect(visible(container)).toBe("46 notes");
  });

  it("shows later in-place changes at once, and types again after `replay` changes", async () => {
    const [text, setText] = createSignal("128 papers");
    const [view, setView] = createSignal("library");
    const { container } = render(() => <TypeOut text={text()} replay={view()} />);
    await frames(20);
    setText("34 of 128 papers");
    await frames(1);
    expect(visible(container)).toBe("34 of 128 papers");
    batch(() => {
      setView("reading");
      setText("3 in progress · 17 to read");
    });
    await frames(1);
    expect(visible(container).length).toBeLessThan("3 in progress · 17 to read".length);
  });

  it("shows the text at once with reduced motion or in instant mode", () => {
    setReducedMotionOverride(true);
    const a = render(() => <TypeOut text="46 notes" />);
    expect(visible(a.container)).toBe("46 notes");
    setReducedMotionOverride(null);
    setInstantMotion(true);
    const b = render(() => <TypeOut text="46 notes" />);
    expect(visible(b.container)).toBe("46 notes");
  });

  it("types a line in at most ~0.4 s, 10–22 ms a character", () => {
    expect(typeOutStep(8)).toBe(22);
    expect(typeOutStep(36) * 36).toBeLessThanOrEqual(400);
    expect(typeOutStep(200)).toBe(10);
  });

  it("types styled parts as one line (Document Settings: mono file name)", async () => {
    const { container } = render(() => <TypeOut text={["Every change is written to ", { text: "template.typ", class: "mono" }]} />);
    expect(container.textContent).toBe("Every change is written to template.typ");
    expect(container.querySelector(".mono")?.textContent).toBe("template.typ");
    await frames(24);
    expect(visible(container)).toBe("Every change is written to template.typ");
  });
});
