import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import type { Settings } from "~/ipc/client";
import { router } from "~/shell/router";
import { EditorPane, VersionPicker, spellLabel } from "../panes/Editor";
import { ExportPane } from "../panes/Export";
import { loadSettings, resetSettingsStoreForTests, settingsDoc } from "../store";

const tick = () => new Promise((r) => setTimeout(r, 0));

const base: Settings = {
  editor: { font_family: "JetBrains Mono", font_size: 13, line_numbers: true, wrap_lines: true, live_preview: "pause", spell_languages: ["en_US"] },
  export: { folder: null, filename_pattern: "{short}_v{version}{-preset}", default_preset: null, open_after_export: false },
};

let writes: Settings[] = [];
let installs: string[][] = [];

function mocks(extra: Handlers = {}) {
  writes = [];
  installs = [];
  mockCommands({
    settings_get: () => base,
    profile_get: () => ({}),
    settings_update: (a) => {
      writes.push(a.settings as Settings);
      return a.settings;
    },
    spell_status: () => ({
      languages: [
        { id: "en_US", label: "English (US)", installed: true, size_bytes: null },
        { id: "de_DE", label: "German", installed: false, size_bytes: 1_200_000 },
      ],
      active: ["en_US"],
    }),
    components_install: (a) => void installs.push(a.ids as string[]),
    ...extra,
  });
}

afterEach(() => {
  clearMocks();
  resetSettingsStoreForTests();
  router.reset({ kind: "home", filter: "all" });
});

describe("Settings › Editor", () => {
  it("writes appearance and preview settings", async () => {
    mocks();
    await loadSettings();
    render(() => <EditorPane />);
    await tick();
    fireEvent.click(screen.getByRole("switch", { name: "Line numbers" }));
    await waitFor(() => expect(writes.at(-1)?.editor?.line_numbers).toBe(false));
    fireEvent.click(screen.getByRole("radio", { name: "Every keystroke" }));
    await waitFor(() => expect(writes.at(-1)?.editor?.live_preview).toBe("keystroke"));
    expect(settingsDoc().editor?.live_preview).toBe("keystroke");
    expect(writes.at(-1)?.editor?.live_preview_user_set).toBe(true);
    // The rest of the section is untouched.
    expect(writes.at(-1)?.editor?.font_family).toBe("JetBrains Mono");
  });

  it("selects Every keystroke for a fresh install (10A, Issue 2b §B2)", async () => {
    mocks({ settings_get: () => ({ ...base, editor: {} }) });
    await loadSettings();
    render(() => <EditorPane />);
    await tick();
    expect(screen.getByRole("radio", { name: "Every keystroke" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "After 400 ms pause" })).not.toBeChecked();
    fireEvent.click(screen.getByRole("radio", { name: "After 400 ms pause" }));
    await waitFor(() => expect(writes.at(-1)?.editor).toMatchObject({ live_preview: "pause", live_preview_user_set: true }));
  });

  it("adds a language and installs its dictionary", async () => {
    mocks();
    await loadSettings();
    render(() => <EditorPane />);
    await waitFor(() => expect(screen.getByRole("button", { name: /Spell check languages: English \(US\)$/ })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /Spell check languages/ }));
    await waitFor(() => expect(screen.getByText("Downloads 1.2 MB")).toBeInTheDocument());
    fireEvent.click(screen.getByText("German"));
    await waitFor(() => expect(writes.at(-1)?.editor?.spell_languages).toEqual(["en_US", "de_DE"]));
    await waitFor(() => expect(installs).toEqual([["dict:de_DE"]]));
    expect(spellLabel(["en_US", "de_DE"], undefined)).toBe("English (US) + German");
    expect(spellLabel([], undefined)).toBe("Off");
  });

  it("rolls back and shows the error when Rust refuses", async () => {
    mocks({ settings_update: () => Promise.reject("disk full") });
    await loadSettings();
    render(() => <EditorPane />);
    await tick();
    fireEvent.click(screen.getByRole("switch", { name: "Wrap long lines" }));
    await waitFor(() => expect(screen.getByRole("alert")).toBeInTheDocument());
    expect(settingsDoc().editor?.wrap_lines).toBe(true);
  });

  it("no longer shows the Typst compiler row (moved to New projects and This project › Writing)", async () => {
    mocks();
    await loadSettings();
    render(() => <EditorPane />);
    await tick();
    expect(screen.queryByText("Typst version")).toBeNull();
    expect(screen.queryByRole("button", { name: "Change…" })).toBeNull();
    expect(screen.getByText("Citation autocomplete")).toBeInTheDocument();
    expect(screen.getByText("Show cite key under paper titles")).toBeInTheDocument();
  });

  it("pins another Typst version after the layout warning", async () => {
    const pins: string[] = [];
    mocks({
      engine_versions: () => [
        { version: "0.15.1", installed: true, size_bytes: null, pinned: true, latest: true },
        { version: "0.14.2", installed: false, size_bytes: 31_000_000, pinned: false, latest: false },
      ],
      engine_pin_version: (a) => void pins.push(a.version as string),
    });
    const onPinned = vi.fn();
    render(() => <VersionPicker projectId="p1" onPinned={onPinned} />);
    await waitFor(() => expect(screen.getByText("31.0 MB")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("option", { name: /0\.14\.2/ }));
    expect(screen.getByText(/Layout may shift/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Download & pin" }));
    await waitFor(() => expect(onPinned).toHaveBeenCalledWith("0.14.2"));
    expect(pins).toEqual(["0.14.2"]);
  });
});

describe("Settings › Export", () => {
  it("previews the pattern live and saves it on Return", async () => {
    mocks();
    await loadSettings();
    render(() => <ExportPane />);
    await tick();
    expect(screen.getByText("e.g. Thesis.pdf · Supervisor review: Thesis-review.pdf")).toBeInTheDocument();
    const field = screen.getByLabelText("File name pattern");
    fireEvent.input(field, { target: { value: "{short}_{title}" } });
    expect(screen.getByRole("alert")).toHaveTextContent("Unknown token {title}");
    fireEvent.input(field, { target: { value: "{short}-final" } });
    expect(screen.getByText("e.g. Thesis-final.pdf")).toBeInTheDocument();
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() => expect(writes.at(-1)?.export?.filename_pattern).toBe("{short}-final"));
  });

  it("writes the default preset and open-after-export", async () => {
    mocks();
    await loadSettings();
    render(() => <ExportPane />);
    await tick();
    fireEvent.click(screen.getByRole("switch", { name: "Open PDF after export" }));
    await waitFor(() => expect(writes.at(-1)?.export?.open_after_export).toBe(true));
    fireEvent.click(screen.getByRole("button", { name: /Default preset/ }));
    fireEvent.click(await screen.findByText("Supervisor review"));
    await waitFor(() => expect(writes.at(-1)?.export?.default_preset).toBe("review"));
  });
});
