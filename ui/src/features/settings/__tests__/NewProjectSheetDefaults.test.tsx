import { cleanup, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { bootstrapFixture, LATEX_TEMPLATES, TEMPLATES } from "~/features/projects/__tests__/fixtures";
import { NewProjectSheet, openNewProjectSheet, resetTemplatesCacheForTests } from "~/features/projects/NewProjectSheet";
import { setBootstrapForTests } from "~/shell/stores";
import { resetSettingsStoreForTests } from "../store";

afterEach(() => {
  cleanup();
  clearMocks();
  resetTemplatesCacheForTests();
  resetSettingsStoreForTests();
});

describe("New projects page values reach the New Project sheet", () => {
  it("starts with the chosen engine and backup choice", async () => {
    // The sheet keeps its bootstrap snapshot, so it also reads the live settings mirror.
    setBootstrapForTests(
      bootstrapFixture({
        github: { login: "lenahoffmann", name: "Lena Hoffmann", avatar_url: null, needs_reconnect: false },
        settings: { general: { show_launch_quote: true } },
      }),
    );
    resetSettingsStoreForTests({ general: { new_project_engine: "latex", new_project_backup: false } }, {});
    mockCommands({
      templates_list: () => [...TEMPLATES, ...LATEX_TEMPLATES],
      templates_match_university: () => null,
      latex_status: () => ({
        managed: { id: "tex-2026", label: "TeX Live 2026", path: "/tex", size_bytes: 1, version: "2026" },
        system: [],
        use_system: null,
        auto_install: true,
        disk_bytes: 1,
        download_bytes: null,
        pinned_by: [],
      }),
    });
    render(() => <NewProjectSheet />);
    openNewProjectSheet();
    await waitFor(() => expect(screen.getByRole("radio", { name: /^LaTeX/ })).toHaveAttribute("aria-checked", "true"));
    expect(screen.getByRole("switch", { name: "Back up to GitHub" })).toHaveAttribute("aria-checked", "false");
  });
});
