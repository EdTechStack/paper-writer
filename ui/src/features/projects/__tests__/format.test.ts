import { cardMeta, chapterBars, daysUntil, dueStat, heroProject, longDate, relativeTime, switcherMeta, switcherTitle } from "../format";
import { DEMO, project, SEED_NOW } from "./fixtures";

const now = new Date(SEED_NOW);

describe("due dates from the frozen now", () => {
  it("renders the hero stat exactly as in Paper 00B", () => {
    expect(daysUntil("2027-02-14", now)).toBe(101);
    expect(dueStat("2027-02-14", now)).toEqual({ value: "14 Feb", caption: "due · 101 days" });
  });
  it("handles today, tomorrow, overdue and missing dates", () => {
    expect(dueStat("2026-11-05", now)?.caption).toBe("due · today");
    expect(dueStat("2026-11-06", now)?.caption).toBe("due · tomorrow");
    expect(dueStat("2026-11-02", now)?.caption).toBe("overdue · 3 days");
    expect(dueStat("2026-11-04", now)?.caption).toBe("overdue · 1 day");
    expect(dueStat(null, now)).toBeNull();
  });
  it("formats the sheet's due token", () => {
    expect(longDate("2027-02-14")).toBe("14 Feb 2027");
  });
});

describe("relative times", () => {
  it("rounds like the design (“edited 2 d ago”)", () => {
    expect(relativeTime("2026-11-03T15:00:00Z", now)).toBe("2 d ago");
    expect(relativeTime("2026-11-05T13:35:30Z", now)).toBe("just now");
    expect(relativeTime("2026-11-05T13:06:00Z", now)).toBe("30 min ago");
    expect(relativeTime("2026-11-05T09:36:00Z", now)).toBe("4 h ago");
    expect(relativeTime("2025-03-10T12:00:00Z", now)).toBe("Mar 2025");
  });
});

describe("meta lines", () => {
  it("matches the 00B card copy", () => {
    expect(cardMeta(DEMO[1]!, now)).toBe("Seminar paper · edited 2 d ago");
    expect(cardMeta(DEMO[2]!, now)).toBe("Workshop paper · edited 5 d ago");
    expect(cardMeta(DEMO[3]!, now)).toBe("Bachelor’s thesis · Jul 2024");
    expect(cardMeta(DEMO[4]!, now)).toBe("Seminar report · Jun 2026");
  });
  it("matches the 00E switcher copy", () => {
    expect(switcherTitle(DEMO[0]!, true)).toBe("Master’s Thesis");
    expect(switcherTitle(DEMO[1]!, false)).toBe("Sparse vs. Dense Retrieval: A Survey");
    expect(switcherMeta(DEMO[0]!, now, true)).toBe("Retrieval-Augmented LMs · Typst");
    expect(switcherMeta(DEMO[1]!, now)).toBe("Seminar paper · LaTeX · edited 2 d ago");
    expect(switcherMeta(project({ ...DEMO[1]!, read_only: true }), now)).toBe("Seminar paper · LaTeX");
    expect(switcherMeta(DEMO[2]!, now)).toBe("Workshop paper · Typst · edited 5 d ago");
    expect(switcherMeta(DEMO[3]!, now)).toBe("Bachelor’s thesis · Submitted");
  });
});

describe("hero", () => {
  it("builds 6 chapter bars and the chapter label", () => {
    expect(chapterBars(DEMO[0]!)).toEqual({ bars: [1, 1, 0.6, 0, 0, 0], label: "Chapter 3 of 6" });
    expect(chapterBars(project({ chapter_progress: [], current_chapter: null })).label).toBeNull();
    expect(chapterBars(project({ chapter_progress: [1, 0.2, null], current_chapter: null })).label).toBe("Chapter 2 of 3");
  });
  it("picks the most recently opened live project", () => {
    expect(heroProject(DEMO)?.id).toBe("p1");
    expect(heroProject([project({ missing: true }), DEMO[2]!])?.id).toBe("p3");
    expect(heroProject([DEMO[3]!])).toBeUndefined();
  });
});
