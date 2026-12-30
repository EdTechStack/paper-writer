import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setInstantMotion, setReducedMotionOverride, tapMotion } from "~/design/motion";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { SettingsPanel } from "../SettingsPanel";
import { registerSettingsPane } from "../panes";
import { settingsPanelSize, PANEL_LARGE, PANEL_LARGE_NARROW, PANEL_NORMAL } from "../panelSize";
import { resetProjectSettingsForTests } from "../projectSettings";
import { resetSettingsStoreForTests } from "../store";
import "../index";

function DummyShortcuts() {
  return <div>Keyboard page</div>;
}
registerSettingsPane("shortcuts", DummyShortcuts);

function install() {
  mockCommands({
    settings_get: () => ({ general: { show_launch_quote: true, open_last_project_on_launch: true } }),
    profile_get: () => ({ name: "Lena Hoffmann" }),
    settings_update: (a) => a.settings,
    profile_update: (a) => a.profile,
  });
}

afterEach(() => {
  cleanup();
  clearMocks();
  setInstantMotion(false);
  setReducedMotionOverride(null);
  tapMotion(null);
  resetSettingsStoreForTests();
  resetProjectSettingsForTests();
  router.reset({ kind: "home", filter: "all" });
  vi.restoreAllMocks();
});

describe("Settings panel size (Issue 13)", () => {
  it("uses the brief's sizes per page and window width", () => {
    expect(settingsPanelSize("general", false)).toEqual(PANEL_NORMAL);
    expect(settingsPanelSize("general", true)).toEqual(PANEL_NORMAL);
    expect(settingsPanelSize("shortcuts", false)).toEqual(PANEL_LARGE);
    expect(settingsPanelSize("shortcuts", true)).toEqual(PANEL_LARGE_NARROW);
    expect(PANEL_NORMAL).toEqual({ width: 980, height: 680 });
    expect(PANEL_LARGE).toEqual({ width: 1300, height: 882 });
    expect(PANEL_LARGE_NARROW).toEqual({ width: 1060, height: 680 });
  });

  it("grows the shell window on Keyboard shortcuts and animates back through motion", async () => {
    setInstantMotion(true);
    const seen: unknown[] = [];
    tapMotion((_el, to) => seen.push(to));
    setBootstrapForTests(bootstrapFixture());
    install();
    const { container } = render(() => (
      <div role="dialog">
        <SettingsPanel arg="shortcuts" close={() => {}} />
      </div>
    ));
    const host = container.querySelector<HTMLElement>('[role="dialog"]')!;
    await waitFor(() => expect(screen.getByText("Keyboard page")).toBeInTheDocument());
    expect(host.style.width).toBe("1300px");
    expect(host.style.height).toBe("882px");
    fireEvent.click(screen.getByRole("button", { name: "General" }));
    await waitFor(() => expect(host.style.width).toBe("980px"));
    expect(host.style.height).toBe("680px");
    expect(seen).toContainEqual({ width: [1300, 980], height: [882, 680] });
  });

  it("jumps to the new size at once when reduced motion is on", async () => {
    setReducedMotionOverride(true);
    setBootstrapForTests(bootstrapFixture());
    install();
    const { container } = render(() => (
      <div role="dialog">
        <SettingsPanel arg="shortcuts" close={() => {}} />
      </div>
    ));
    const host = container.querySelector<HTMLElement>('[role="dialog"]')!;
    await waitFor(() => expect(screen.getByText("Keyboard page")).toBeInTheDocument());
    expect(host.style.width).toBe("1300px");
    fireEvent.click(screen.getByRole("button", { name: "General" }));
    await waitFor(() => expect(host.style.width).toBe("980px"));
    expect(host.style.height).toBe("680px");
  });

  it("uses 1060×680 and the icon-only sidebar under 1240 px", async () => {
    const original = window.matchMedia;
    Object.defineProperty(window, "matchMedia", {
      writable: true,
      configurable: true,
      value: () => ({
        matches: true,
        media: "(max-width: 1239px)",
        addEventListener: () => {},
        removeEventListener: () => {},
      }),
    });
    try {
      setInstantMotion(true);
      setBootstrapForTests(bootstrapFixture());
      install();
      const { container } = render(() => (
        <div role="dialog">
          <SettingsPanel arg="shortcuts" close={() => {}} />
        </div>
      ));
      const host = container.querySelector<HTMLElement>('[role="dialog"]')!;
      await waitFor(() => expect(screen.getByText("Keyboard page")).toBeInTheDocument());
      expect(host.style.width).toBe("1060px");
      expect(host.style.height).toBe("680px");
      // The icon-only sidebar still names its buttons for screen readers.
      expect(screen.getByRole("button", { name: "General" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Search settings" })).toBeInTheDocument();
    } finally {
      if (original === undefined) delete (window as unknown as { matchMedia?: unknown }).matchMedia;
      else Object.defineProperty(window, "matchMedia", { writable: true, configurable: true, value: original });
    }
  });
});
