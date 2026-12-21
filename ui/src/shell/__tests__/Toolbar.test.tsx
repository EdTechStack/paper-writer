import { createSignal } from "solid-js";
import { render, screen } from "@solidjs/testing-library";
import { dispatch } from "../actions";
import { installDefaultActions } from "../defaults";
import { router } from "../router";
import { useToolbar, type ToolbarConfig } from "../toolbarStore";
import { setSidebarCollapsed } from "../ui";
import { Toolbar } from "../Toolbar";

function Harness(props: { config: ToolbarConfig }) {
  useToolbar(() => props.config);
  return <Toolbar />;
}

describe("shell Toolbar", () => {
  afterEach(() => setSidebarCollapsed(false));

  it("shows Back/Forward only while the sidebar is collapsed", () => {
    render(() => <Harness config={{ title: "Library" }} />);
    expect(screen.queryByRole("button", { name: "Back (⌘[)" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Forward (⌘])" })).not.toBeInTheDocument();

    setSidebarCollapsed(true);
    expect(screen.getByRole("button", { name: "Back (⌘[)" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Forward (⌘])" })).toBeInTheDocument();
  });

  it("lays trailing controls out on the list column and actions on the pane column", () => {
    render(() => (
      <Harness
        config={{
          title: "Library",
          trailing: <span>list controls</span>,
          actions: <span>pane actions</span>,
          layout: { side: 340, gutter: 20 },
        }}
      />
    ));
    const grid = document.querySelector<HTMLElement>("[data-toolbar-columns]");
    expect(grid).not.toBeNull();
    expect(grid!.style.getPropertyValue("--tb-side")).toBe("340px");
    expect(grid!.style.getPropertyValue("--tb-gutter")).toBe("20px");
    expect(screen.getByText("list controls")).toBeInTheDocument();
    expect(screen.getByText("pane actions")).toBeInTheDocument();
  });

  it("updates a JSX subtitle when the toolbar config rebuilds it (History)", async () => {
    const [state, setState] = createSignal("Saving…");
    function Live() {
      // The config itself depends on the state, so each change builds a new span.
      useToolbar(() => {
        const text = state();
        return { title: "History", subtitle: <span>{text}</span> };
      });
      return <Toolbar />;
    }
    render(() => <Live />);
    expect(screen.getByText("Saving…")).toBeInTheDocument();
    setState("Backed up");
    await Promise.resolve();
    const live = screen.getAllByText("Backed up").filter((el) => !el.closest('[aria-hidden="true"]'));
    expect(live).toHaveLength(1);
  });

  it("keeps the subtitle line while it loads, so the title does not jump", () => {
    const [sub, setSub] = createSignal<string | undefined>(undefined);
    function Loading() {
      useToolbar(() => ({ title: "Reading", subtitle: sub() }));
      return <Toolbar />;
    }
    const { unmount } = render(() => <Loading />);
    const line = () => document.querySelector("[data-toolbar] h1")?.nextElementSibling;
    // Declared but not loaded yet: the line is already there (empty).
    expect(line()).toBeTruthy();
    expect(line()?.textContent).toBe("");
    setSub("3 in progress · 17 to read");
    expect(line()?.textContent).toBe("3 in progress · 17 to read");
    unmount();
    // A view without a subtitle keeps the single-line title.
    render(() => <Harness config={{ title: "Export" }} />);
    expect(document.querySelector("[data-toolbar] h1")?.nextElementSibling).toBeNull();
  });

  it("keeps ⌘[ working while the sidebar is open", () => {
    installDefaultActions();
    const back = vi.spyOn(router, "back").mockImplementation(() => {});
    setSidebarCollapsed(false);
    dispatch("nav.back");
    expect(back).toHaveBeenCalledTimes(1);
    back.mockRestore();
  });
});
