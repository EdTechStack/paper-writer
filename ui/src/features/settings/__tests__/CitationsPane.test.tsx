import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { SettingsPanel } from "../SettingsPanel";
import { resetSettingsStoreForTests } from "../store";
import { CitationStyleSheetHost } from "~/features/citations/styles/CitationStyleSheet";
import { closeCitationStyleSheet } from "~/features/citations/styles/request";
import { resetStyleTableForTests } from "~/features/citations/styles/table";
import { STYLES } from "~/features/citations/styles/__tests__/fixtures";
import "../index";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("Settings › Citations default style (Issue 11)", () => {
  afterEach(() => {
    clearMocks();
    closeCitationStyleSheet();
    resetStyleTableForTests();
    resetSettingsStoreForTests();
  });

  it("opens the same picker with Template default first and saves a chosen style", async () => {
    const saved: Settings[] = [];
    mockCommands({
      citations_styles: () => STYLES,
      settings_get: () => ({ citations: { default_style: null } }),
      profile_get: () => ({ name: "Lena Hoffmann" }),
      settings_update: (a) => {
        saved.push(a.settings as Settings);
        return a.settings;
      },
    });
    render(() => (
      <>
        <SettingsPanel arg="citations" close={() => {}} />
        <CitationStyleSheetHost />
      </>
    ));
    await tick();
    const trigger = await screen.findByRole("button", { name: "Citation style for new projects: Template default" });
    fireEvent.click(trigger);
    const rows = await screen.findAllByRole("radio");
    expect(rows[0]!.getAttribute("aria-label")).toContain("Template default");
    expect(rows[0]).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("radio", { name: /^IEEE\./ }));
    await waitFor(() => expect(saved.length).toBe(1));
    expect(saved[0]!.citations?.default_style).toBe("ieee");
  });
});
