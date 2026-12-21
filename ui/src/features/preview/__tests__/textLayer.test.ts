import type { PageTextDto, TextRunDto } from "~/ipc/client";
import { BASE_SCALE } from "../layout";
import { findTextRange, fitScale, joinPieces, layerStyle, pageTextString, renderTextLayer, segmentRect, segmentsOf, selectedText } from "../textLayer";

function run(text: string, x: number, y: number, line: number, charW = 5, size = 10): TextRunDto {
  const chars = Array.from(text);
  return {
    text,
    x_pt: x,
    y_pt: y,
    width_pt: chars.length * charW,
    height_pt: 12,
    baseline_pt: y + 9,
    size_pt: size,
    char_x: chars.map((_, i) => i * charW),
    line,
    source: null,
  };
}

const PAGE: PageTextDto = {
  page: 22,
  hash: "ab".repeat(16),
  runs: [run("Large language models", 62, 100, 0), run("[14].", 200, 100, 0), run("Retrieval-augmented models", 62, 118, 1)],
};

/** Every glyph 5 pt wide at size 10 (the fake font matches the page exactly). */
const measure = (t: string, size: number) => Array.from(t).length * size * 0.5;

describe("text layer geometry", () => {
  it("splits runs into words placed with char_x (pt)", () => {
    const segs = segmentsOf(PAGE);
    expect(segs.map((s) => s.text)).toEqual(["Large ", "language ", "models", "[14].", "Retrieval-augmented ", "models"]);
    const language = segs[1]!;
    expect(language.x).toBe(62 + 6 * 5);
    expect(language.w).toBe(9 * 5);
    expect(language.y).toBe(100);
    expect(language.h).toBe(12);
    // Last word of a run ends at the run's width.
    expect(segs[2]!.x + segs[2]!.w).toBe(62 + 21 * 5);
  });

  it("pt → px at 100 % and 200 % zoom", () => {
    const seg = segmentsOf(PAGE)[1]!;
    const at1 = segmentRect(seg, BASE_SCALE);
    expect(at1.left).toBeCloseTo(92 * (548 / 595.28), 6);
    expect(at1.width).toBeCloseTo(45 * (548 / 595.28), 6);
    const at2 = segmentRect(seg, 2 * BASE_SCALE);
    expect(at2.left).toBeCloseTo(2 * at1.left, 6);
    expect(at2.top).toBeCloseTo(2 * at1.top, 6);
    expect(at2.height).toBeCloseTo(2 * at1.height, 6);
    expect(layerStyle(595.28, 841.89, 2 * BASE_SCALE)).toEqual({ width: "595.28px", height: "841.89px", transform: `scale(${2 * BASE_SCALE})` });
  });

  it("stretches each word to its exact width", () => {
    const seg = { ...segmentsOf(PAGE)[1]!, w: 54 };
    expect(fitScale(seg, measure)).toBeCloseTo(54 / 45, 6);
    expect(fitScale(segmentsOf(PAGE)[0]!, measure)).toBeCloseTo(1, 6);
  });

  it("falls back to one span per run without char_x", () => {
    const segs = segmentsOf({ ...PAGE, runs: [{ ...run("a b", 10, 10, 0), char_x: [] }] });
    expect(segs).toHaveLength(1);
    expect(segs[0]!.w).toBe(15);
  });

  it("renders spans in pt with the horizontal fit", () => {
    const layer = document.createElement("div");
    layer.dataset.textLayer = "";
    renderTextLayer(layer, PAGE, (t, size) => measure(t, size) / 2);
    const spans = layer.querySelectorAll("span");
    expect(spans).toHaveLength(6);
    expect(spans[1]!.style.left).toBe("92px");
    expect(spans[1]!.style.top).toBe("100px");
    expect(spans[1]!.style.fontSize).toBe("10px");
    expect(spans[1]!.style.transform).toBe("scaleX(2.0000)");
    expect(layer.dataset.hash).toBe(PAGE.hash);
  });
});

describe("copy", () => {
  it("joins lines with line breaks and separated runs with a space", () => {
    expect(pageTextString(PAGE)).toBe("Large language models [14].\nRetrieval-augmented models");
    expect(joinPieces([{ text: "end ", line: 0, run: 0 }, { text: "next", line: 1, run: 1 }])).toBe("end\nnext");
  });

  it("copies exactly the selected range across lines", () => {
    const root = document.createElement("div");
    const layer = document.createElement("div");
    layer.dataset.textLayer = "";
    root.append(layer);
    document.body.append(root);
    renderTextLayer(layer, PAGE, measure);
    const spans = layer.querySelectorAll("span");
    const r = document.createRange();
    r.setStart(spans[1]!.firstChild!, 4); // "uage …"
    r.setEnd(spans[4]!.firstChild!, 9); // "…Retrieval"
    expect(selectedText(root, r)).toBe("uage models [14].\nRetrieval");
    root.remove();
  });

  it("finds a sentence across a line break (03G deep link)", () => {
    const root = document.createElement("div");
    const layer = document.createElement("div");
    layer.dataset.textLayer = "";
    root.append(layer);
    renderTextLayer(layer, PAGE, measure);
    const r = findTextRange(root, /models \[14\]\. Retrieval-augmented/)!;
    expect(r).not.toBeNull();
    expect(selectedText(root, r)).toBe("models [14].\nRetrieval-augmented");
    expect(findTextRange(root, /nowhere/)).toBeNull();
  });
});
