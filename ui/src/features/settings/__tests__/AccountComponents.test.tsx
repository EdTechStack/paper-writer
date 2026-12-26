import { render, screen } from "@solidjs/testing-library";
import type { ComponentStatus } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { AccountPane, unusedEngines } from "../panes/Account";
import { resetSettingsStoreForTests } from "../store";

const row = (over: Partial<ComponentStatus>): ComponentStatus => ({
  id: "typst-engine",
  label: "Typst compiler",
  detail: null,
  version: "0.15.1",
  installed_version: "0.15.1",
  size: 12 << 20,
  installed_size: 28 << 20,
  bundled: false,
  state: { phase: "installed" },
  ...over,
});

afterEach(() => {
  clearMocks();
  resetSettingsStoreForTests();
});

describe("Settings › Account › Components", () => {
  it("offers Remove only for what was downloaded, not for the engine in the Linux package", async () => {
    mockCommands({
      github_account: () => null,
      components_status: () => ({
        components: [row({ bundled: true }), row({ id: "fonts-thesis", label: "Thesis fonts" })],
        latest_typst: "0.15.1",
        typst_ready: true,
        offline: false,
      }),
      settings_get: () => ({ general: {} }),
      profile_get: () => ({ name: "Lena Hoffmann" }),
    });
    render(() => <AccountPane />);
    expect(await screen.findByText("Typst compiler")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Remove" })).toHaveLength(1);
  });

  it("never counts the bundled engine as unused", () => {
    const list = [row({ bundled: true }), row({ id: "typst-engine" })];
    expect(unusedEngines(list, new Set(), "0.16.0")).toEqual([list[1]]);
  });
});
