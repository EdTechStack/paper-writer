import { fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setUpdaterStatusForTests } from "~/features/updates/store";
import { UpdatesSection } from "../panes/Updates";
import { resetSettingsStoreForTests } from "../store";

afterEach(() => {
  setUpdaterStatusForTests(null);
  resetSettingsStoreForTests();
  vi.restoreAllMocks();
});

describe("updates without in-place install", () => {
  it("shows Download instead of Restart to Update and opens the release page", () => {
    resetSettingsStoreForTests({
      general: { open_last_project_on_launch: true, show_launch_quote: true, ui_language: "en" },
    });
    setUpdaterStatusForTests({
      state: {
        state: "download",
        version: "0.9.1",
        notes_url: "https://github.com/EdTechStack/paper-writer/releases/tag/v0.9.1",
      },
      current: "0.9.0",
      last_checked: null,
    });
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    render(() => <UpdatesSection />);
    expect(screen.getByText("Check for updates automatically")).toBeInTheDocument();
    expect(screen.getByText(/Update available · v0\.9\.1/)).toBeInTheDocument();
    expect(screen.getByText(/Get the new version from the releases page/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Restart to Update" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Download" }));
    expect(open).toHaveBeenCalledWith(
      "https://github.com/EdTechStack/paper-writer/releases/tag/v0.9.1",
      "_blank",
      "noopener",
    );
  });
});
