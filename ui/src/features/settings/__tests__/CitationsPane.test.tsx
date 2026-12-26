import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { SettingsPanel } from "../SettingsPanel";
import { resetSettingsStoreForTests } from "../store";
import "../index";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("Settings › Citations default style (Issue 11)", () => {
  afterEach(() => {
    clearMocks();
    resetSettingsStoreForTests();
  });

  it("shows Template default first and saves a chosen style", async () => {
    const saved: Settings[] = [];
    mockCommands({
      settings_get: () => ({ citations: { default_style: null } }),
      profile_get: () => ({ name: "Lena Hoffmann" }),
      settings_update: (a) => {
        saved.push(a.settings as Settings);
        return a.settings;
      },
    });
    render(() => <SettingsPanel arg="citations" close={() => {}} />);
    await tick();
    const trigger = await screen.findByRole("button", { name: "Default citation style: Template default" });
    fireEvent.click(trigger);
    const items = await screen.findAllByRole("menuitemradio");
    expect(items[0]!.textContent).toContain("Template default");
    fireEvent.click(screen.getByRole("menuitemradio", { name: "IEEE" }));
    await waitFor(() => expect(saved.length).toBe(1));
    expect(saved[0]!.citations?.default_style).toBe("ieee");
  });
});
