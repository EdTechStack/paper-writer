import { render, screen } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { OverleafSheetHost } from "../OverleafSheet";
import { closeOverleafSheet, openOverleafSheet } from "../request";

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

afterEach(() => {
  clearMocks();
  closeOverleafSheet();
});

describe("Overleaf token state on Linux", () => {
  it("says Kept until you quit when the token is only in memory", async () => {
    setBootstrapForTests(bootstrapFixture());
    mockCommands({});
    render(() => <OverleafSheetHost />);
    openOverleafSheet({ tab: "git", tokenState: "session" });
    expect(await screen.findByPlaceholderText("Kept until you quit")).toBeInTheDocument();
  });

  it("says Saved in keyring when it was saved", async () => {
    setBootstrapForTests(bootstrapFixture());
    mockCommands({});
    render(() => <OverleafSheetHost />);
    openOverleafSheet({ tab: "git", tokenState: "saved" });
    expect(await screen.findByPlaceholderText("Saved in keyring")).toBeInTheDocument();
  });
});
