import {
  layoutFor,
  NavStack,
  navigation,
  rememberZoomSource,
  router,
  sameRoute,
  takeZoomSourceFor,
  viewKey,
  type Route,
} from "../router";
import { contextualSection, selectedNavId } from "../Sidebar";

const lib: Route = { kind: "project", projectId: "p1", view: "library" };
const ms: Route = { kind: "project", projectId: "p1", view: "manuscript" };
const home: Route = { kind: "home", filter: "all" };

describe("NavStack", () => {
  it("pushes, goes back and forward, and drops forward history on push", () => {
    const s = new NavStack(1);
    expect(s.canBack).toBe(false);
    s.push(2);
    s.push(3);
    expect(s.current).toBe(3);
    expect(s.back()).toBe(true);
    expect(s.back()).toBe(true);
    expect(s.back()).toBe(false);
    expect(s.current).toBe(1);
    expect(s.forward()).toBe(true);
    expect(s.current).toBe(2);
    s.push(4);
    expect(s.canForward).toBe(false);
    s.back();
    expect(s.current).toBe(2);
  });
  it("ignores pushing the current entry and caps its length", () => {
    const s = new NavStack(0, undefined, 3);
    expect(s.push(0)).toBe(false);
    s.push(1);
    s.push(2);
    s.push(3);
    s.back();
    s.back();
    expect(s.back()).toBe(false);
    expect(s.current).toBe(1);
  });
});

describe("router", () => {
  beforeEach(() => router.reset(home));

  it("navigates with a back/forward stack (⌘[ / ⌘])", () => {
    router.navigate(lib);
    router.navigate(ms);
    expect(router.current()).toEqual(ms);
    expect(router.canBack()).toBe(true);
    router.back();
    expect(router.current()).toEqual(lib);
    expect(router.canForward()).toBe(true);
    router.forward();
    expect(router.current()).toEqual(ms);
    router.back();
    router.back();
    expect(router.current()).toEqual(home);
    expect(router.canBack()).toBe(false);
  });

  it("replace does not grow history; same-route navigation is a no-op", () => {
    router.navigate(lib);
    router.navigate({ ...lib }, {});
    router.navigate(ms, { replace: true });
    router.back();
    expect(router.current()).toEqual(home);
  });

  it("maps routes to view keys, layouts and sidebar state", () => {
    expect(viewKey(lib)).toBe("project:library");
    expect(viewKey({ kind: "templates" })).toBe("templates");
    expect(layoutFor({ kind: "onboarding", step: "welcome" })).toBe("bare");
    expect(layoutFor(home)).toBe("window");
    expect(sameRoute(lib, { kind: "project", projectId: "p1", view: "library" })).toBe(true);
    expect(selectedNavId(home)).toBe("home:all");
    expect(selectedNavId({ kind: "templates" })).toBe("home:templates");
    expect(selectedNavId(ms)).toBe("project:manuscript");
  });

  it("exposes the last navigation kind for A1/A2 direction hints", () => {
    router.navigate(lib);
    expect(navigation()).toMatchObject({ kind: "push", to: lib });
    router.navigate(ms);
    router.back();
    expect(navigation()).toMatchObject({ kind: "back", from: ms, to: lib });
    router.forward();
    expect(navigation()).toMatchObject({ kind: "forward", from: lib, to: ms });
    router.navigate(home, { replace: true });
    expect(navigation().kind).toBe("replace");
    router.reset(lib);
    expect(navigation().kind).toBe("reset");
  });

  it("remembers a zoom source per history entry once (A3 Back)", () => {
    const el = document.createElement("div");
    const rect = new DOMRect(10, 20, 100, 30);
    rememberZoomSource(lib, { el, rect });
    expect(takeZoomSourceFor(lib)).toEqual({ el, rect });
    expect(takeZoomSourceFor(lib)).toBeUndefined();
  });

  it("shows OUTLINE on Write routes and COLLECTIONS on every other project route (C7)", () => {
    expect(contextualSection(ms)).toBe("outline");
    expect(contextualSection({ ...lib, view: "frontmatter" })).toBe("outline");
    for (const view of ["library", "reading", "notes", "citations", "history", "export"] as const) {
      expect(contextualSection({ ...lib, view })).toBe("collections");
    }
    expect(contextualSection(home)).toBeNull();
  });
});
