import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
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

describe("Settings › New projects: default citation style (Issue 11)", () => {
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
        <SettingsPanel arg="new-projects" close={() => {}} />
        <CitationStyleSheetHost />
      </>
    ));
    await tick();
    const trigger = await screen.findByRole("button", { name: "Citation style: Template default" });
    fireEvent.click(trigger);
    const first = await screen.findByRole("radio", { name: /^Template default/ });
    expect(first).toHaveAttribute("aria-checked", "true");
    expect(within(first.closest<HTMLElement>("[role=dialog]")!).getAllByRole("radio")[0]).toBe(first);
    fireEvent.click(screen.getByRole("radio", { name: /^IEEE\./ }));
    await waitFor(() => expect(saved.length).toBe(1));
    expect(saved[0]!.citations?.default_style).toBe("ieee");
  });
});
