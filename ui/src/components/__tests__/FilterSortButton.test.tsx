import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { FilterSortButton, filterSortSubtitle, type FilterSortSection } from "../FilterSortButton";

function Harness(props: { onFilter?: (value: string) => void }) {
  const [show, setShow] = createSignal("all");
  const [sort, setSort] = createSignal("newest");
  const sections = (): FilterSortSection[] => [
    {
      id: "show",
      label: "Show",
      value: show(),
      onChange: (value) => {
        setShow(value);
        props.onFilter?.(value);
      },
      options: [
        { value: "all", label: "All papers", count: 128 },
        { value: "unread", label: "Unread", count: 34 },
        { value: "annotated", label: "Annotated", count: 52 },
      ],
    },
    {
      id: "sort",
      label: "Sort by",
      value: sort(),
      onChange: setSort,
      options: [
        { value: "newest", label: "Newest first" },
        { value: "oldest", label: "Oldest first" },
      ],
    },
  ];
  return (
    <>
      <FilterSortButton sections={sections()} />
      <span>{filterSortSubtitle({ filter: show() === "all" ? undefined : "Unread", count: show() === "all" ? 128 : 34, total: 128, noun: "papers", sort: sort() === "newest" ? "newest first" : "oldest first" })}</span>
    </>
  );
}

describe("FilterSortButton", () => {
  it("opens the Show / Sort menu and changes the value", () => {
    const onFilter = vi.fn();
    render(() => <Harness onFilter={onFilter} />);
    const trigger = screen.getByRole("button", { name: "Filter & sort" });
    expect(trigger).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(trigger);
    expect(screen.getByRole("menu", { name: "Filter & sort" })).toBeInTheDocument();
    expect(screen.getByRole("menuitemradio", { name: /All papers/ })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("menuitemradio", { name: /Unread/ }));
    expect(onFilter).toHaveBeenCalledWith("unread");
    expect(screen.getByText("Unread · 34 of 128 papers · newest first")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Filter & sort" })).toHaveAttribute("aria-pressed", "true");
  });

  it("stays quiet for the first Show option and follows the sort choice", () => {
    render(() => <Harness />);
    expect(screen.getByText("128 papers · newest first")).toBeInTheDocument();
  });

  it("formats the subtitle with and without a filter", () => {
    expect(filterSortSubtitle({ filter: "Unread", count: 34, total: 128, noun: "papers", sort: "newest first" })).toBe(
      "Unread · 34 of 128 papers · newest first",
    );
    expect(filterSortSubtitle({ count: 128, noun: "papers", sort: "newest first" })).toBe("128 papers · newest first");
    expect(filterSortSubtitle({ filter: "Supervisor", count: 6, noun: "notes" })).toBe("Supervisor · 6 notes");
  });
});
