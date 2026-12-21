import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { reportError } from "./reportErrors";

describe("UI error reporting", () => {
  afterEach(() => clearMocks());

  it("sends the message and stack to the crash report command", async () => {
    let args: Record<string, unknown> | undefined;
    mockCommands({
      crash_report_ui: (a) => {
        args = a;
        return null;
      },
    });
    const result = await reportError("boom", "at Component");
    expect(result.ok).toBe(true);
    expect(args).toEqual({ message: "boom", stack: "at Component" });
  });

  it("never rejects when the backend is unavailable", async () => {
    mockCommands({});
    const result = await reportError("boom");
    expect(result.ok).toBe(false);
  });
});
