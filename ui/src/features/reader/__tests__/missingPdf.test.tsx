import { fireEvent, render, screen } from "@solidjs/testing-library";
import type { PaperDetail } from "~/ipc/client";
import { MissingPdfCell } from "~/features/library/Cells";
import { MissingPdfColumn, VersionNotice } from "../ReaderView";
import { sourceLabel } from "../missingPdf";

const DETAIL = {
  arxiv: "9912.10000",
  page_count: 19,
  highlights: Array.from({ length: 14 }, () => ({})),
  attachments: [
    {
      sha: "0123456789abcdef",
      label: "arXiv v4",
      pages: 19,
      primary: true,
      source_url: "https://arxiv.org/pdf/9912.10000",
      file_name: "9912.10000.pdf",
      status: "missing",
    },
  ],
} as unknown as PaperDetail;

describe("missing PDF (02D/02E)", () => {
  it("labels the source line from the attachment URL", () => {
    expect(sourceLabel(DETAIL)).toBe("From arxiv.org/abs/9912.10000 · 19 pages");
    expect(
      sourceLabel({
        ...DETAIL,
        arxiv: null,
        attachments: [{ ...DETAIL.attachments[0]!, source_url: "https://doi.org/10.1145/1234" }],
      } as unknown as PaperDetail),
    ).toBe("From doi.org/10.1145/1234 · 19 pages");
    expect(sourceLabel({ ...DETAIL, attachments: [] } as unknown as PaperDetail)).toBe("From arxiv.org/abs/9912.10000 · 19 pages");
  });

  it("renders the badge (01J)", () => {
    render(() => <MissingPdfCell />);
    expect(screen.getByText("PDF not on this Mac")).toBeTruthy();
    expect(screen.queryByText("Downloading…")).toBeNull();
  });

  it("renders the downloading state (01J)", () => {
    render(() => <MissingPdfCell downloading />);
    expect(screen.getByText("Downloading…")).toBeTruthy();
    expect(screen.queryByText("PDF not on this Mac")).toBeNull();
  });

  it("renders the placeholder with both actions (02D)", () => {
    const clicks: string[] = [];
    render(() => (
      <MissingPdfColumn
        detail={DETAIL}
        busy={false}
        onDownload={() => clicks.push("download")}
        onChoose={() => clicks.push("choose")}
      />
    ));
    expect(screen.getByText("The PDF isn’t on this Mac")).toBeTruthy();
    expect(screen.getByText(/Your 14 highlights/)).toBeTruthy();
    fireEvent.click(screen.getByText("Download again"));
    fireEvent.click(screen.getByText("Choose File…"));
    expect(clicks).toEqual(["download", "choose"]);
    expect(screen.getByText("From arxiv.org/abs/9912.10000 · 19 pages")).toBeTruthy();
  });

  it("explains a different version and counts not-found highlights (02E)", () => {
    const dismissed: boolean[] = [];
    render(() => <VersionNotice notFound={1} onDismiss={() => dismissed.push(true)} />);
    expect(screen.getByText(/different version of the PDF/)).toBeTruthy();
    expect(screen.getByText(/1 not found/)).toBeTruthy();
    fireEvent.click(screen.getByText("OK"));
    expect(dismissed).toEqual([true]);
  });
});
