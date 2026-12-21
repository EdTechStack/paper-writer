import { render } from "@solidjs/testing-library";
import { setInstantMotion, tapMotion } from "~/design/motion";
import { RouteOutlet } from "../Window";
import { registerView, router, type Route } from "../router";
import { useToolbar } from "../toolbarStore";

const tick = () => new Promise((r) => setTimeout(r, 0));

const library: Route = { kind: "project", projectId: "p1", view: "library" };
const notes: Route = { kind: "project", projectId: "p1", view: "notes" };

describe("RouteOutlet swap (A1/A2)", () => {
  beforeAll(() => {
    registerView("project:library", () => <div data-view="library">Library</div>);
    registerView("project:notes", () => <div data-view="notes">Notes</div>);
    setInstantMotion(false);
  });

  it("replaces the view at once: no copy of the old view over the new one", async () => {
    // Owner (gate 3): the old tab's text fading over a still-loading Notes /
    // Manuscript read as flicker, and jumped when Document Settings hid the
    // toolbar. The new view enters by itself (quick fade + small rise).
    router.reset(library);
    const { container } = render(() => <RouteOutlet />);
    const wrapper = container.firstElementChild as HTMLElement;
    expect(wrapper.dataset.view).toBeUndefined();
    expect(wrapper.querySelector("[data-view=library]")).toBeInTheDocument();
    router.navigate(notes);
    await tick();
    expect(wrapper.querySelector("[data-view=notes]")).toBeInTheDocument();
    expect(wrapper.querySelector("[data-view=library]")).toBeNull();
    expect(wrapper.querySelector('[aria-hidden="true"]')).toBeNull();
  });

  it("mounts the next view once: the leaving view keeps its own route", async () => {
    // The 'blank tab on first open' bug: the leaving entry re-rendered with the
    // new route, mounted the new view a second time and its cleanup then reset
    // what the real one had set up.
    let mounts = 0;
    registerView("project:reading", () => {
      mounts += 1;
      return <div data-view="reading">Reading</div>;
    });
    router.reset(library);
    render(() => <RouteOutlet />);
    router.navigate({ kind: "project", projectId: "p1", view: "reading" });
    await tick();
    await tick();
    expect(mounts).toBe(1);
  });

  it("shows the new view at full opacity at once (only a small snappy slide)", async () => {
    const seen: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    router.reset(library);
    render(() => <RouteOutlet />);
    router.navigate(notes);
    await tick();
    await tick();
    tapMotion(null);
    expect(seen.some((to) => "opacity" in to)).toBe(false);
    expect(seen.some((to) => "y" in to)).toBe(true);
  });

  it("does not slide a view that draws its own toolbar band (Notes, Document Settings)", async () => {
    registerView("project:frontmatter", () => {
      useToolbar(() => ({ title: "Document Settings", hidden: true }));
      return <div data-view="frontmatter">Document Settings</div>;
    });
    const seen: Array<Record<string, unknown>> = [];
    router.reset(library);
    render(() => <RouteOutlet />);
    await tick(); // the outlet's own mount entrance is not part of this check
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    router.navigate({ kind: "project", projectId: "p1", view: "frontmatter" });
    await tick();
    await tick();
    tapMotion(null);
    expect(seen).toEqual([]);
  });
});

