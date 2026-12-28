import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { describe, expect, it, vi } from "vitest";
import type { CslError } from "../model";
import { CitationStylePicker } from "../CitationStylePicker";
import { STYLES } from "./fixtures";

const renderPicker = (props: Partial<Parameters<typeof CitationStylePicker>[0]> = {}) => {
  const onSelect = vi.fn();
  const onPoint = vi.fn();
  const out = render(() => (
    <CitationStylePicker engine="typst" styles={STYLES} current="apa" onSelect={onSelect} onPoint={onPoint} {...props} />
  ));
  return { ...out, onSelect, onPoint };
};

describe("CitationStylePicker", () => {
  it("is a radio group with real names, plain words and the example", () => {
    renderPicker({ hintStyle: "ieee" });
    const group = screen.getByRole("radiogroup", { name: "Citation style" });
    expect(group).toBeInTheDocument();
    const apa = screen.getByRole("radio", { name: /APA 7th\. Name, year and page\. \(Khan, 2018, p\. 4\)/ });
    expect(apa).toHaveAttribute("aria-checked", "true");
    const ieee = screen.getByRole("radio", { name: /IEEE\. Short numbers\..*\[1, p\. 4\].*Often used in Computer Science/ });
    expect(ieee).toHaveAttribute("aria-checked", "false");
    expect(screen.getByText("Often used in Computer Science")).toBeInTheDocument();
  });

  it("pointer and arrow keys show the style on the page; click and Enter apply", () => {
    const { onSelect } = renderPicker();
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "apa");
    const ieee = screen.getByRole("radio", { name: /^IEEE\./ });
    fireEvent.pointerEnter(ieee);
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "ieee");
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.click(ieee);
    expect(onSelect).toHaveBeenCalledWith("ieee");

    const apa = screen.getByRole("radio", { name: /^APA 7th\./ });
    apa.focus();
    fireEvent.keyDown(apa, { key: "ArrowDown" });
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "harvard-cite-them-right");
    expect(onSelect).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Enter" });
    expect(onSelect).toHaveBeenLastCalledWith("harvard-cite-them-right");
  });

  it("moving the mouse out while a row has keyboard focus returns the page to the focused row", () => {
    renderPicker();
    const apa = screen.getByRole("radio", { name: /^APA 7th\./ });
    const ieee = screen.getByRole("radio", { name: /^IEEE\./ });
    apa.focus();
    fireEvent.pointerEnter(ieee);
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "ieee");
    fireEvent.pointerLeave(screen.getByRole("radiogroup", { name: "Citation style" }));
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "apa");
  });

  it("new-project mode only reports the choice and writes nothing; the add row asks the step to check a file", () => {
    const onSelect = vi.fn();
    const onAddFile = vi.fn();
    render(
      () => (
        <CitationStylePicker
          engine="typst"
          styles={STYLES}
          current={null}
          templateDefault="apa"
          mode="new-project"
          onSelect={onSelect}
          onAddFile={onAddFile}
        />
      ),
    );
    expect(screen.getByRole("button", { name: /Add your university/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Add your university/ }));
    expect(onAddFile).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("radio", { name: /^APA 7th\./ }).getAttribute("aria-label")).toContain("Template default");
    fireEvent.click(screen.getByRole("radio", { name: /^IEEE\./ }));
    expect(onSelect).toHaveBeenCalledWith("ieee");
  });

  it("new-project mode without an add handler still hides the add row", () => {
    render(
      () => (
        <CitationStylePicker
          engine="typst"
          styles={STYLES}
          current={null}
          templateDefault="apa"
          mode="new-project"
          onSelect={() => {}}
        />
      ),
    );
    expect(screen.queryByRole("button", { name: /Add your university/ })).toBeNull();
  });

  it("shows the generated page with coloured, underlined parts, references and footnotes", () => {
    const { container } = renderPicker({ current: "chicago-notes" });
    expect(document.querySelector("[data-style-page]")).toHaveAttribute("data-style-page", "chicago-notes");
    expect(screen.getByText("References")).toBeInTheDocument();
    expect(container.textContent).toContain("Text citations look like this.1");
    expect(container.textContent).toContain("Khan, On Office Letters, 4.");
    // who/year/page parts are marked with distinct CSS classes (colour + underline).
    expect(container.querySelectorAll("span").length).toBeGreaterThan(10);
    expect(screen.getByText("Who")).toBeInTheDocument();
    expect(screen.getByText("Year")).toBeInTheDocument();
    expect(screen.getByText("Page")).toBeInTheDocument();
  });

  it("only offers the engine's styles; LaTeX has no Harvard and no add row", () => {
    renderPicker({ engine: "latex", current: "authoryear", onAddFile: vi.fn() });
    expect(screen.getByRole("radio", { name: /^Author and year\./ })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: /^Numbers\./ })).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: /Harvard/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Add your university/ })).toBeNull();
  });

  it("shows the add file row on Typst and keeps errors in the sheet", () => {
    const onAddFile = vi.fn();
    const [error, setError] = createSignal<CslError | null>(null);
    render(() => (
      <CitationStylePicker
        engine="typst"
        styles={STYLES}
        current="apa"
        onAddFile={onAddFile}
        addError={error()}
        onChooseAnother={vi.fn()}
      />
    ));
    fireEvent.click(screen.getByRole("button", { name: /Add your university’s style file/ }));
    expect(onAddFile).toHaveBeenCalled();
    setError({
      title: "This file can’t be used",
      body: "“uni-bonn-old.csl” only points to another style. Ask for the full style file, then add it again.",
    });
    expect(screen.getByRole("alert")).toHaveTextContent("This file can’t be used");
    expect(screen.getByText(/uni-bonn-old\.csl/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose another file…" })).toBeInTheDocument();
  });

  it("template lock: every row greyed out, nothing selectable by mouse or keyboard", () => {
    const onSelect = vi.fn();
    render(
      () => (
        <CitationStylePicker
          engine="latex"
          styles={STYLES}
          current="acl"
          currentStyle={{ id: "acl", name: "ACL", kind: "author-date" }}
          locked
          onSelect={onSelect}
          onAddFile={vi.fn()}
        />
      ),
    );
    const rows = screen.getAllByRole("radio");
    expect(rows.every((r) => r.getAttribute("aria-disabled") === "true")).toBe(true);
    expect(rows.every((r) => r.tabIndex === -1)).toBe(true);
    const acl = screen.getByRole("radio", { name: /ACL.*Set by the template/ });
    expect(acl).toHaveAttribute("aria-checked", "true");
    fireEvent.click(acl);
    fireEvent.keyDown(acl, { key: "ArrowDown" });
    fireEvent.keyDown(acl, { key: "Enter" });
    expect(onSelect).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: /Add your university/ })).toBeNull();
    expect(screen.queryByText(/Not sure/)).toBeNull();
  });

  it("works without an engine or network (static examples only)", () => {
    // No commands are mocked or called: render and switch purely from examples.json.
    const { onSelect } = renderPicker();
    const chicago = screen.getByRole("radio", { name: /^Chicago author-date\./ });
    fireEvent.pointerEnter(chicago);
    expect(document.body.textContent).toContain("Text citations look like this (Khan 2018, 4).");
    fireEvent.click(chicago);
    expect(onSelect).toHaveBeenCalledWith("chicago-author-date");
  });
});
