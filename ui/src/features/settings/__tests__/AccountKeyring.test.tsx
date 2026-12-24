import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { GithubAccount } from "~/ipc/client";
import { resetSettingsStoreForTests } from "../store";
import { AccountPane } from "../panes/Account";

vi.mock("~/lib/platform", async (original) => {
  const actual = await original<Record<string, unknown>>();
  return {
    ...actual,
    platform: "linux",
    isMac: false,
    isWindows: false,
    isLinux: true,
    byPlatform: (values: Record<string, unknown>, on = "linux") =>
      on === "mac" ? values.mac : on === "linux" ? (values.linux ?? values.windows) : values.windows,
  };
});

const base: GithubAccount = {
  login: "lena",
  name: "Lena Hoffmann",
  avatar_url: null,
  needs_reconnect: false,
};

let current: GithubAccount | null = { ...base, keychain: "session-missing" };
let allowCalls = 0;
let opened: string[] = [];

function mocks() {
  allowCalls = 0;
  opened = [];
  vi.spyOn(window, "open").mockImplementation((url) => {
    opened.push(String(url));
    return null;
  });
  mockCommands({
    github_account: () => current,
    github_allow_keychain: () => {
      allowCalls++;
      current = { ...base };
      return current;
    },
    help_page_url: () => "https://edtechstack.github.io/paper-writer/docs/linux-keyring/",
    components_status: () => ({ components: [], latest_typst: "0.15.1", typst_ready: false, offline: false }),
    settings_get: () => ({ general: {} }),
    profile_get: () => ({ name: "Lena Hoffmann" }),
  });
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  resetSettingsStoreForTests();
});

describe("Linux 17B — No keyring (Settings › Account)", () => {
  it("shows the grey card with How to install and Try again, and saves on Try again", async () => {
    current = { ...base, keychain: "session-missing" };
    mocks();
    render(() => <AccountPane />);
    expect(await screen.findByText("GitHub will ask you to sign in again next time")).toBeInTheDocument();
    expect(
      screen.getByText(
        "This computer has no keyring to keep your sign-in safe. Install GNOME Keyring or KWallet, then try again.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/signed in until you quit/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(allowCalls).toBe(1));
    await waitFor(() => expect(screen.queryByText("GitHub will ask you to sign in again next time")).toBeNull());
  });

  it("shows the locked wording when the keyring is locked", async () => {
    current = { ...base, keychain: "session-locked" };
    mocks();
    render(() => <AccountPane />);
    expect(await screen.findByText("Your keyring is locked. Unlock it, then try again.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "How to install" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("shows the next-start row when the computer did not remember the sign-in", async () => {
    current = { ...base, keychain: "not-remembered" };
    mocks();
    render(() => <AccountPane />);
    expect(
      await screen.findByText(
        "This computer didn’t remember your sign-in. Your work is safe here and backs up once you sign in.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("Connect GitHub")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Connect GitHub…" })).toBeInTheDocument();
    expect(screen.queryByText("GitHub will ask you to sign in again next time")).toBeNull();
  });

  it("opens the linux-keyring guide from How to install", async () => {
    current = { ...base, keychain: "session-missing" };
    mocks();
    render(() => <AccountPane />);
    fireEvent.click(await screen.findByRole("button", { name: "How to install" }));
    await waitFor(() =>
      expect(opened).toEqual(["https://edtechstack.github.io/paper-writer/docs/linux-keyring/"]),
    );
  });
});
