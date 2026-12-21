import { beforeEach, describe, expect, it, vi } from "vitest";

const open = vi.fn();
const call = vi.fn();

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: (...args: unknown[]) => open(...args) }));
vi.mock("~/ipc/client", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  inTauri: true,
  call: (...args: unknown[]) => call(...args),
  commands: { libraryChoosePdf: (...args: unknown[]) => ({ args }) },
}));

import { choosePdfFile } from "../missingPdf";

describe("Choose File… (02D)", () => {
  beforeEach(() => {
    open.mockReset();
    call.mockReset();
  });

  it("treats cancelling the picker as cancelled, not an error", async () => {
    open.mockResolvedValue(null);
    await expect(choosePdfFile("p", "k")).resolves.toBe("cancelled");
    expect(call).not.toHaveBeenCalled();
  });

  it("reports a rejected file as failed", async () => {
    open.mockResolvedValue("/tmp/not-really.pdf");
    call.mockResolvedValue({ ok: false, error: { message: "This file is not a PDF" } });
    await expect(choosePdfFile("p", "k")).resolves.toBe("failed");
  });

  it("reports an accepted file as saved", async () => {
    open.mockResolvedValue("/tmp/paper.pdf");
    call.mockResolvedValue({ ok: true, data: {} });
    await expect(choosePdfFile("p", "k")).resolves.toBe("saved");
  });
});
