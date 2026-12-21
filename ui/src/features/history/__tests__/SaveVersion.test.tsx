import { fireEvent, render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import type { MilestonePreview } from "~/ipc/client";
import { closeSaveVersion, openSaveVersion } from "../dialogs";
import { SaveVersionHost } from "../SaveVersion";

const PREVIEW: MilestonePreview = {
  has_changes: true,
  next_label: "v25",
  suggested_title: "Revised §3.2 Adaptive retrieval",
  summary: "v25 · Writing +186 −12 words · 2 notes · 3 highlights",
  previous_label: "v24",
  previous_title: "Drafted Table 3.1 and §3.1",
};

describe("05C Save Milestone popover", () => {
  it("shows the preloaded suggestion, note field and summary", async () => {
    render(() => <SaveVersionHost />);
    openSaveVersion({ projectId: "p", preview: PREVIEW });
    expect(await screen.findByDisplayValue("Revised §3.2 Adaptive retrieval")).toBeInTheDocument();
    expect(screen.getByPlaceholderText("Add a note (optional)")).toBeInTheDocument();
    expect(screen.getByText("v25 · Writing +186 −12 words · 2 notes · 3 highlights")).toBeInTheDocument();
    expect(screen.getByText(/Everything since v24/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save v25" })).toBeEnabled();
    closeSaveVersion();
  });

  it("disables Save and names the last milestone when nothing changed", async () => {
    render(() => <SaveVersionHost />);
    openSaveVersion({
      projectId: "p",
      preview: {
        has_changes: false,
        next_label: "v25",
        suggested_title: "",
        summary: "No changes since v24",
        previous_label: "v24",
        previous_title: "Drafted Table 3.1 and §3.1",
      },
    });
    expect(
      await screen.findByText("No changes since v24. Everything is already saved in “Drafted Table 3.1 and §3.1”."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save v25" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    closeSaveVersion();
  });
});
