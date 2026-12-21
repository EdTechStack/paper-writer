import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { GeneralPane } from "../panes/General";
import { appIconArtwork, appIconSrc } from "../appIcon";
import { loadSettings, resetSettingsStoreForTests, settingsDoc } from "../store";

const tick = () => new Promise((r) => setTimeout(r, 0));

const base: Settings = { general: { open_last_project_on_launch: true, show_launch_quote: true, ui_language: "en" } };

let writes: Settings[] = [];
function mocks(extra: Handlers = {}) {
  writes = [];
  mockCommands({
    settings_get: () => base,
    profile_get: () => ({}),
    settings_update: (a) => {
      writes.push(a.settings as Settings);
      return a.settings;
    },
    ...extra,
  });
}

afterEach(() => {
  clearMocks();
  resetSettingsStoreForTests();
});

describe("app icon", () => {
  it("maps choices to artworks; Automatic (and no choice yet) is White", () => {
    expect(appIconArtwork("automatic")).toBe("/brand/app-icon-white.svg");
    expect(appIconArtwork("vellum")).toBe("/brand/app-icon-vellum.svg");
    resetSettingsStoreForTests({});
    expect(appIconSrc()).toBe("/brand/app-icon-white.svg");
    resetSettingsStoreForTests({ general: { app_icon: "ink" } });
    expect(appIconSrc()).toBe("/brand/app-icon-ink.svg");
  });

  it("selects Automatic by default, saves a click and moves with the arrow keys", async () => {
    mocks();
    await loadSettings();
    render(() => <GeneralPane />);
    await tick();
    const group = screen.getByRole("radiogroup", { name: "App icon" });
    const radios = screen.getAllByRole("radio");
    expect(radios.map((r) => r.textContent)).toEqual(["Automatic", "White", "Dark", "Ink", "Hyperlink", "Graphite", "Vellum"]);
    expect(screen.getByRole("radio", { name: "Automatic" })).toHaveAttribute("aria-checked", "true");

    fireEvent.click(screen.getByRole("radio", { name: "Hyperlink" }));
    await waitFor(() => expect(writes.at(-1)?.general?.app_icon).toBe("hyperlink"));
    expect(screen.getByRole("radio", { name: "Hyperlink" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: "Hyperlink" })).toHaveAttribute("tabindex", "0");

    fireEvent.keyDown(group, { key: "ArrowRight" });
    await waitFor(() => expect(settingsDoc().general?.app_icon).toBe("graphite"));
    expect(document.activeElement).toBe(screen.getByRole("radio", { name: "Graphite" }));
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    // Wraps from Automatic to the last tile.
    await waitFor(() => expect(settingsDoc().general?.app_icon).toBe("vellum"));
  });

  it("rolls back and shows the error when saving fails", async () => {
    mocks({ settings_update: () => Promise.reject("disk full") });
    await loadSettings();
    render(() => <GeneralPane />);
    await tick();
    fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
    await waitFor(() => expect(screen.getByRole("alert")).toBeInTheDocument());
    expect(settingsDoc().general?.app_icon ?? "automatic").toBe("automatic");
    expect(screen.getByRole("radio", { name: "Automatic" })).toHaveAttribute("aria-checked", "true");
  });
});
