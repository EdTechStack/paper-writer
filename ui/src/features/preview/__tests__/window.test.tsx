import { render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setWriteSessionForTests } from "~/features/write/session";
import { setProjectsForTests } from "~/shell/stores";
import { project } from "~/features/projects/__tests__/fixtures";
import { demoSession } from "../demo";
import { setPreviewDemo } from "../PreviewPane";
import { previewStatus, PreviewWindow } from "../window";

const PID = "p-window";

afterEach(() => {
  clearMocks();
  setWriteSessionForTests(PID, null);
  setPreviewDemo(null);
  setProjectsForTests([], null);
});

describe("preview window (03C)", () => {
  it("subtitle: live status with compile time and page", () => {
    expect(previewStatus({ duration_ms: 38.2, stale: false, ok: true }, 22, 42)).toBe("Live · compiled in 38 ms · page 23 of 42");
    expect(previewStatus({ duration_ms: 50, stale: true, ok: false }, 0, 42)).toBe("Showing last successful build · page 1 of 42");
    expect(previewStatus(null, 0, 0)).toBe("Compiling…");
  });

  it("only the preview: title, live status, page pill with zoom; restores the saved zoom", async () => {
    mockCommands({
      preview_window_state_get: () => ({ x: null, y: null, width: 720, height: 900, zoom: 1.5 }),
      engine_viewport: () => null,
      ui_hints_seen: () => [],
    });
    setProjectsForTests([project({ id: PID, kind: "masters-thesis" })], null);
    setWriteSessionForTests(PID, demoSession(PID));
    setPreviewDemo({ url: (_p, page, hash) => `about:blank#${page}-${hash}` });
    render(() => <PreviewWindow projectId={PID} />);
    expect(screen.getByRole("heading", { name: "Preview — Master’s Thesis" })).toBeInTheDocument();
    expect(screen.getByText("Live · compiled in 38 ms · page 1 of 42")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("150%")).toBeInTheDocument());
    expect(screen.getByText("1 / 42")).toBeInTheDocument();
    // No pane header (↗) in the window.
    expect(screen.queryByRole("button", { name: /Open preview in a new window/ })).toBeNull();
  });
});
