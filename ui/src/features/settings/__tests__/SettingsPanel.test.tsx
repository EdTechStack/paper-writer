import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { SettingsPanel } from "../SettingsPanel";
import { GeneralPane } from "../panes/General";
import { resetSettingsStoreForTests, settingsDoc, updateSettings } from "../store";
import "../index";

const tick = () => new Promise((r) => setTimeout(r, 0));

const base: Settings = {
  general: { open_last_project_on_launch: true, show_launch_quote: true, ui_language: "en" },
};

function mocks(extra: Handlers = {}) {
  mockCommands({
    settings_get: () => base,
    profile_get: () => ({ name: "Lena Hoffmann" }),
    settings_update: (a) => a.settings,
    profile_update: (a) => a.profile,
    github_account: () => null,
    components_status: () => ({ components: [], latest_typst: "0.15.1", typst_ready: false, offline: false }),
    ...extra,
  });
}

afterEach(() => {
  clearMocks();
  resetSettingsStoreForTests();
});

describe("settings search", () => {
  it("filters rows across panes and marks the matched characters", async () => {
    mocks();
    render(() => <SettingsPanel arg="general" close={() => {}} />);
    await tick();
    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();

    const input = screen.getByRole("searchbox", { name: "Search settings" });
    fireEvent.input(input, { target: { value: "line numbers" } });
    await tick();
    // Only "Line numbers" (Editor pane) matches; the header reports it.
    expect(screen.getByText(/1 setting matches/)).toBeInTheDocument();
    const marks = [...document.querySelectorAll("mark")].map((m) => m.textContent);
    expect(marks).toEqual(["Line", "numbers"]);

    // A subtitle-only match across another pane.
    fireEvent.input(input, { target: { value: "pdf recompile" } });
    await tick();
    expect(screen.getByText(/1 setting matches/)).toBeInTheDocument();

    fireEvent.input(input, { target: { value: "zzzz" } });
    await tick();
    expect(screen.getByText(/No settings match/)).toBeInTheDocument();

    // Esc clears the query (and does not bubble to close the panel).
    const onKey = vi.fn();
    document.addEventListener("keydown", onKey);
    fireEvent.keyDown(input, { key: "Escape" });
    document.removeEventListener("keydown", onKey);
    expect(onKey).not.toHaveBeenCalled();
    await tick();
    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();
  });
});

describe("optimistic settings", () => {
  it("rolls a toggle back and shows an inline error when settings_update fails", async () => {
    let calls = 0;
    mocks({
      settings_update: () => {
        calls++;
        throw { kind: "Io", message: "disk full", detail: null };
      },
    });
    resetSettingsStoreForTests(base);
    render(() => <GeneralPane />);
    const sw = screen.getByRole("switch", { name: "Show launch quote" });
    expect(sw).toHaveAttribute("aria-checked", "true");
    fireEvent.click(sw);
    // Applied immediately…
    expect(sw).toHaveAttribute("aria-checked", "false");
    // …then rolled back with an inline error.
    await waitFor(() => expect(sw).toHaveAttribute("aria-checked", "true"));
    expect(calls).toBe(1);
    expect(screen.getByRole("alert")).toHaveTextContent("disk full");
    expect(settingsDoc().general?.show_launch_quote).toBe(true);
  });

  it("keeps the value Rust returns on success", async () => {
    mocks({ settings_update: (a) => ({ ...(a.settings as Settings), log_filter: "info" }) });
    resetSettingsStoreForTests(base);
    const r = await updateSettings((s) => ({ ...s, general: { ...s.general, show_launch_quote: false } }));
    expect(r.ok).toBe(true);
    expect(settingsDoc().general?.show_launch_quote).toBe(false);
    expect(settingsDoc().log_filter).toBe("info");
  });
});

describe("onboarding state is owned by onboarding", () => {
  it("keeps the on-disk onboarding section when a stale panel copy saves another setting", async () => {
    const onDisk: Settings = { ...base, onboarding: { done: true, step: null, backup_choice: "github", pending_repo: null } };
    let written: Settings | undefined;
    mocks({
      settings_get: () => onDisk,
      settings_update: (a) => (written = a.settings as Settings),
    });
    // Panel loaded while onboarding was still running.
    resetSettingsStoreForTests({ ...base, onboarding: { done: false, step: "about-you", backup_choice: null, pending_repo: null } });
    await updateSettings((s) => ({ ...s, general: { ...s.general, show_launch_quote: false } }));
    expect(written?.onboarding?.done).toBe(true);
    expect(written?.general?.show_launch_quote).toBe(false);
  });

  it("still writes onboarding when the update changes it (Reset onboarding)", async () => {
    let written: Settings | undefined;
    mocks({ settings_update: (a) => (written = a.settings as Settings) });
    resetSettingsStoreForTests({ ...base, onboarding: { done: true, step: null, backup_choice: null, pending_repo: null } });
    await updateSettings((s) => ({ ...s, onboarding: { ...s.onboarding, done: false, step: null } }));
    expect(written?.onboarding?.done).toBe(false);
  });
});
