import { render } from "@solidjs/testing-library";
import { vi } from "vitest";
import { setInstantMotion, tapMotion, type Keyframes } from "~/design/motion";

vi.mock("../Sidebar", () => ({ Sidebar: () => <aside style={{ width: "244px" }}>sidebar</aside> }));
vi.mock("../Toolbar", () => ({ Toolbar: () => null }));
vi.mock("~/features/recovery/Banners", () => ({ RecoveryBanners: () => null }));

import { Window } from "../Window";
import { router } from "../router";
import { setSidebarCollapsed } from "../ui";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("sidebar collapse / expand (A7)", () => {
  afterEach(() => {
    tapMotion(null);
    setSidebarCollapsed(false);
  });

  it("drives width, slide and overshoot from one bouncy spring, both ways", async () => {
    setInstantMotion(false);
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    const calls: Array<{ el: Element; to: Keyframes; t: unknown }> = [];
    tapMotion((el, to, t) => calls.push({ el, to, t }));
    render(() => <Window>{<div>content</div>}</Window>);

    setSidebarCollapsed(true);
    await tick();
    setSidebarCollapsed(false);
    await tick();

    // One spring value drives slot width, card slide and the overshoot swing,
    // for closing and opening alike, both with the sidebar spring (bounce).
    const drives = calls.filter((c) => "--sb-w" in (c.to as object));
    expect(drives.map((c) => (c.to as Record<string, string>)["--sb-w"])).toEqual(["0px", "244px"]);
    for (const c of drives) expect(c.t).toMatchObject({ type: "spring", bounce: 0.28 });
    // Nothing animates the main column on its own (that was the jump).
    const main = document.querySelector("main")?.parentElement;
    expect(calls.some((c) => c.el === main)).toBe(false);
  });
});
