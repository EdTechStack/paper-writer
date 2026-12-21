import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import type { AboutInfo, Notice } from "~/ipc/client";
import { AboutPanel, displayVersion } from "../AboutPanel";
import {
  AcknowledgementsPanel,
  filterNotices,
  grouped,
  licenseName,
  shortLicense,
} from "../AcknowledgementsPanel";
import { LATEX_ROWS, TYPST_ROWS, closeTypstBasics, openTypstBasics, TypstBasicsSheet } from "../BasicsSheet";

const info: AboutInfo = {
  name: "Paper Writer",
  version: "0.9.0-rc.1",
  typst_version: "0.15.1",
  tex_version: "TeX Live 2026",
  website_url: "https://example.test/",
  repo_url: "https://example.test/repo",
  docs_url: "https://example.test/docs",
  discussions_url: "https://example.test/discuss",
  license: "MIT OR Apache-2.0",
};

const notices: Notice[] = [
  { group: "app", name: "Tauri", version: "2.12.4", license: "MIT OR Apache-2.0", url: "https://tauri.app", text: "Copyright Tauri" },
  { group: "app", name: "Typst", version: "0.15.1", license: "Apache-2.0", url: null, text: "Copyright Typst" },
  {
    group: "fonts",
    name: "DM Sans",
    version: "2.0",
    license: "OFL-1.1",
    url: "https://fonts.example",
    text: "Copyright 2014 The DM Sans Project Authors\n\nSIL Open Font License 1.1",
  },
];

afterEach(cleanup);

describe("about window", () => {
  it("formats the board's version string", () => {
    expect(displayVersion("0.9.0-rc.1")).toBe("0.9.0 (rc.1)");
    expect(displayVersion("1.2.3")).toBe("1.2.3");
  });

  it("renders name, version, engines and links", () => {
    render(() => <AboutPanel info={info} onAcknowledgements={() => {}} />);
    expect(screen.getByRole("heading", { name: "Paper Writer" })).toBeInTheDocument();
    expect(screen.getByText("Version 0.9.0 (rc.1)")).toBeInTheDocument();
    expect(screen.getByText("Typst 0.15.1")).toBeInTheDocument();
    expect(screen.getByText("TeX Live 2026")).toBeInTheDocument();
    expect(screen.getByText("Website")).toBeInTheDocument();
    expect(screen.getByText("GitHub")).toBeInTheDocument();
    expect(screen.getByText("Acknowledgements")).toBeInTheDocument();
    expect(screen.getByText("Free and open source · MIT or Apache 2.0")).toBeInTheDocument();
  });

  it("names the missing LaTeX engine plainly", () => {
    render(() => <AboutPanel info={{ ...info, tex_version: null }} onAcknowledgements={() => {}} />);
    expect(screen.getByText("LaTeX not installed")).toBeInTheDocument();
  });
});

describe("acknowledgements", () => {
  it("shortens SPDX tags like the board", () => {
    expect(shortLicense("MIT OR Apache-2.0")).toBe("MIT · Apache");
    expect(shortLicense("GPL-2.0 WITH linking exception")).toBe("GPL-2 + LE");
    expect(shortLicense("OFL-1.1")).toBe("OFL-1.1");
    expect(licenseName("OFL-1.1")).toBe("SIL Open Font License 1.1");
  });

  it("filters by name and license and groups in board order", () => {
    expect(filterNotices(notices, "dm").map((n) => n.name)).toEqual(["DM Sans"]);
    expect(filterNotices(notices, "apache").map((n) => n.name)).toEqual(["Tauri", "Typst"]);
    expect(grouped(notices).map((g) => g.group)).toEqual(["app", "fonts"]);
  });

  it("selects the first row and shows its license text", () => {
    render(() => <AcknowledgementsPanel notices={notices} />);
    expect(screen.getAllByText("Tauri").length).toBeGreaterThan(0);
    expect(screen.getByText("Copyright Tauri")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /DM Sans/ }));
    expect(screen.getByText(/Copyright 2014 The DM Sans Project Authors/)).toBeInTheDocument();
    expect(screen.getByText("Version 2.0 · SIL Open Font License 1.1")).toBeInTheDocument();
  });

  it("shows the board's no-match state", () => {
    render(() => <AcknowledgementsPanel notices={notices} />);
    const search = screen.getByRole("searchbox");
    fireEvent.input(search, { target: { value: "pandoc" } });
    expect(screen.getByText("No matches")).toBeInTheDocument();
    expect(screen.getByText("Nothing called “pandoc” ships with Paper Writer.")).toBeInTheDocument();
  });
});

describe("basics sheets", () => {
  it("lists the Typst quick reference", () => {
    openTypstBasics();
    render(() => <TypstBasicsSheet />);
    expect(screen.getByRole("heading", { name: "Typst Basics" })).toBeInTheDocument();
    expect(screen.getByText("Chapter and section")).toBeInTheDocument();
    expect(screen.getByText("= Introduction")).toBeInTheDocument();
    expect(screen.getByText("#figure")).toBeInTheDocument();
    cleanup();
    closeTypstBasics();
  });

  it("keeps the LaTeX rows on 0.15-era Typst/LaTeX syntax", () => {
    expect(TYPST_ROWS).toHaveLength(11);
    expect(LATEX_ROWS).toHaveLength(11);
    const text = (rows: typeof TYPST_ROWS) => rows.flatMap((r) => r.tokens.map((t) => t.text)).join("");
    expect(text(TYPST_ROWS)).toContain("#pagebreak()");
    expect(text(LATEX_ROWS)).toContain("\\newpage");
    expect(text(LATEX_ROWS)).toContain("\\cite");
  });
});
