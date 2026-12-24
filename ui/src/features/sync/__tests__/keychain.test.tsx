import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, test } from "vitest";
import { setReducedMotionOverride } from "~/design/motion";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import { KeychainSheetHost } from "../KeychainSheet";

const account = { login: "lenahoffmann", name: "Lena Hoffmann", avatar_url: null, needs_reconnect: false };

afterEach(() => {
  clearMocks();
  setBootstrapForTests(null);
});

test("after an update the note opens by itself; a Deny pauses backups and offers a retry", async () => {
  setReducedMotionOverride(true);
  let calls = 0;
  mockCommands({
    github_allow_keychain: () => {
      calls += 1;
      if (calls === 1) throw { kind: "Auth", message: "macOS didn't allow Paper Writer to use your GitHub sign-in" };
      return account;
    },
  });
  setBootstrapForTests(bootstrapFixture({ github: { ...account, keychain: "confirm" } }));
  render(() => <KeychainSheetHost />);

  expect(await screen.findByText("One more step after the update")).toBeTruthy();
  expect(screen.getByText("Always Allow")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  expect(await screen.findByText("Backups are paused")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Try Again" }));
  await waitFor(() => expect(screen.queryByText("Backups are paused")).toBeNull());
  expect(calls).toBe(2);
});
