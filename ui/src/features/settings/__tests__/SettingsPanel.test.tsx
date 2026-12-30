import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { SettingsPanel } from "../SettingsPanel";
import { settings } from "~/shell/slots";
import { GeneralPane, SafeGraphicsRow } from "../panes/General";
import {
  consumeSettingsScrollEnd,
  patchGeneral,
  requestGraphicsSection,
  requestSettingsScrollEnd,
  resetSettingsStoreForTests,
  settingsDoc,
  updateSettings,
} from "../store";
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

describe("settings slot open", () => {
  it("every open(page) goes to that page; open() without a page keeps the page", async () => {
    mocks();
    const Host = () => <SettingsPanel arg={settings.arg()} openSeq={settings.openSeq()} close={settings.close} />;
    try {
      settings.open("general");
      render(() => <Host />);
      await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());

      fireEvent.click(screen.getByRole("button", { name: "Editor" }));
      await waitFor(() => expect(screen.getByRole("heading", { name: "Editor" })).toBeInTheDocument());
      // Same page text as the first open, after the user moved away.
      settings.open("general");
      await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());
      fireEvent.click(screen.getByRole("button", { name: "Editor" }));
      await waitFor(() => expect(screen.getByRole("heading", { name: "Editor" })).toBeInTheDocument());
      settings.open("editor");
      await waitFor(() => expect(screen.getByRole("heading", { name: "Editor" })).toBeInTheDocument());

      // open() without a page keeps the current page.
      settings.open();
      await tick();
      expect(screen.getByRole("heading", { name: "Editor" })).toBeInTheDocument();
    } finally {
      settings.close();
    }
  });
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
    expect(screen.getByText(/1 setting · 1 for all projects/)).toBeInTheDocument();
    const marks = [...document.querySelectorAll("mark")].map((m) => m.textContent);
    expect(marks).toEqual(["Line", "numbers"]);

    // A keyword-only match across another pane.
    fireEvent.input(input, { target: { value: "pdf recompile" } });
    await tick();
    expect(screen.getByText(/1 setting · 1 for all projects/)).toBeInTheDocument();

    fireEvent.input(input, { target: { value: "zzzz" } });
    await tick();
    expect(screen.getByText("No settings for “zzzz”")).toBeInTheDocument();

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

  it("saves the Linux safe graphics switch, shows Restart while it differs, and rolls back on failure", async () => {
    let restarts = 0;
    mocks({
      settings_update: (a) => a.settings,
      graphics_status: () => ({ env_set: false, running_safe: false }),
      app_restart: () => {
        restarts++;
        return null;
      },
    });
    resetSettingsStoreForTests(base);
    const { unmount } = render(() => <SafeGraphicsRow />);
    const sw = screen.getByRole("switch", { name: "Use safe graphics mode" });
    expect(sw).toHaveAttribute("aria-checked", "false");
    expect(screen.queryByRole("button", { name: "Restart" })).toBeNull();
    fireEvent.click(sw);
    await waitFor(() => expect(settingsDoc().general?.safe_graphics_mode).toBe(true));
    expect(sw).toHaveAttribute("aria-checked", "true");
    expect(settingsDoc().general?.safe_graphics_user_set).toBe(true);
    // Running app still has safe graphics off: Restart shows.
    const restart = await screen.findByRole("button", { name: "Restart" });
    fireEvent.click(restart);
    await waitFor(() => expect(restarts).toBe(1));
    // Flipping back matches the running app, so the button leaves.
    fireEvent.click(sw);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Restart" })).toBeNull());
    unmount();

    mocks({
      settings_update: () => Promise.reject({ kind: "Io", message: "disk full", detail: null }),
      graphics_status: () => ({ env_set: false, running_safe: false }),
    });
    resetSettingsStoreForTests(base);
    render(() => <SafeGraphicsRow />);
    const again = screen.getByRole("switch", { name: "Use safe graphics mode" });
    fireEvent.click(again);
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("disk full"));
    expect(again).toHaveAttribute("aria-checked", "false");
    expect(settingsDoc().general?.safe_graphics_mode ?? false).toBe(false);
  });

  it("shows why the app turned safe graphics on and disables the switch when set outside", async () => {
    mocks({
      settings_update: (a) => a.settings,
      graphics_status: () => ({ env_set: false, running_safe: true }),
    });
    resetSettingsStoreForTests({
      ...base,
      general: { ...base.general, safe_graphics_mode: true, safe_graphics_auto: "known" },
    });
    const { unmount } = render(() => <SafeGraphicsRow />);
    expect(screen.getByText(/runs better with this computer's graphics/)).toBeInTheDocument();
    const sw = screen.getByRole("switch", { name: "Use safe graphics mode" });
    expect(sw).toHaveAttribute("aria-checked", "true");
    expect(screen.queryByRole("button", { name: "Restart" })).toBeNull();
    unmount();

    mocks({ graphics_status: () => ({ env_set: true, running_safe: false }) });
    resetSettingsStoreForTests({
      ...base,
      general: { ...base.general, safe_graphics_mode: true, safe_graphics_auto: "blank-dmabuf" },
    });
    render(() => <SafeGraphicsRow />);
    expect(await screen.findByText("This is set on this computer, outside Paper Writer.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Use safe graphics mode" })).toBeDisabled();
  });

  it("shows the Graphics section for 17C deep links on any platform and consumes the scroll flag", () => {
    mocks({ graphics_status: () => ({ env_set: false, running_safe: false }) });
    resetSettingsStoreForTests(base);
    requestGraphicsSection();
    requestSettingsScrollEnd();
    expect(consumeSettingsScrollEnd()).toBe(true);
    expect(consumeSettingsScrollEnd()).toBe(false);
    render(() => <GeneralPane />);
    expect(screen.getByRole("switch", { name: "Use safe graphics mode" })).toBeInTheDocument();
  });

  it("keeps an automatic safe graphics state sent by a 17C deep link", async () => {
    mocks();
    resetSettingsStoreForTests(base);
    await updateSettings(
      patchGeneral({ safe_graphics_mode: true, safe_graphics_user_set: false, safe_graphics_auto: "blank-dmabuf" }),
    );
    expect(settingsDoc().general?.safe_graphics_mode).toBe(true);
    expect(settingsDoc().general?.safe_graphics_user_set).toBe(false);
    expect(settingsDoc().general?.safe_graphics_auto).toBe("blank-dmabuf");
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
