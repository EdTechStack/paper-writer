import { render, screen } from "@solidjs/testing-library";
import { afterEach } from "vitest";
import { toast, ToastHost } from "../Toast";

afterEach(() => toast.clear());

describe("toasts for screen readers", () => {
  it("exposes the stack as a labelled region", () => {
    render(() => <ToastHost />);
    expect(screen.getByRole("region", { name: "Notifications" })).toBeInTheDocument();
  });

  it("announces each toast politely with its title and meta", () => {
    render(() => <ToastHost />);
    toast.show({ title: "Exported", meta: "PDF/A-2b validated · 42 pages", timestamp: "now" });
    const status = screen.getByRole("status");
    expect(status).toHaveAttribute("aria-live", "polite");
    expect(status).toHaveTextContent("Exported");
    expect(status).toHaveTextContent("PDF/A-2b validated · 42 pages");
    // A12: the stack can FLIP rows after one leaves.
    expect(status).toHaveAttribute("data-flip-key");
  });

  it("updates one toast in place instead of stacking a second one", () => {
    render(() => <ToastHost />);
    const before = toast.list().filter((t) => !t.leaving).length;
    const id = toast.show({ title: "Exporting…", duration: null });
    toast.update(id, { title: "Exported", meta: "Done" });
    expect(toast.list().filter((t) => !t.leaving)).toHaveLength(before + 1);
    const updated = toast.list().find((t) => t.id === id);
    expect(updated?.title).toBe("Exported");
    expect(updated?.meta).toBe("Done");
  });
});
