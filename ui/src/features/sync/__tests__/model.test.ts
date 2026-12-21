import {
  backedUpCounts,
  backupDetail,
  backupRowSubtitle,
  backupSummary,
  cloudTone,
  conflictBannerMeta,
  conflictBannerTitle,
  conflictFileSubtitle,
  conflictSheetTitle,
  largeFileNotice,
  remoteProjectMeta,
  resolveToastTitle,
  retryHint,
  shortWhen,
  targetPathLabel,
} from "../model";
import { CONFLICTS, REMOTE, SEED_NOW, status } from "./fixtures";

describe("backup copy", () => {
  it("summarises every state in plain language", () => {
    expect(backupSummary(status(), SEED_NOW)).toBe("Backed up 4 min ago");
    expect(backupSummary(status({ ahead_by: 3 }), SEED_NOW)).toBe("3 changes waiting to back up");
    expect(backupSummary(status({ state: "pushing", ahead_by: 1 }), SEED_NOW)).toBe("Backing up 1 change…");
    expect(backupSummary(status({ state: "failed", reason: "You’re offline." }), SEED_NOW)).toBe("Backup failed");
    expect(backupDetail(status({ state: "failed", reason: "You’re offline." }))).toBe("You’re offline.");
    expect(backupSummary(status({ state: "not-connected" }), SEED_NOW)).toBe("Not backed up yet");
    expect(backupSummary(status({ state: "needs-access" }), SEED_NOW)).toBe(
      "Backup needs access to your GitHub repository.",
    );
    expect(backupSummary(status({ state: "local-only" }), SEED_NOW)).toBe("Only on this Mac");
    expect(backupSummary(status({ last_push_at: null, milestones_backed_up: 0 }), SEED_NOW)).toBe("Not backed up yet");
  });

  it("never says commit, push or repository in the status line", () => {
    for (const s of [
      status(),
      status({ state: "failed", reason: "Network unavailable" }),
      status({ state: "not-connected" }),
      status({ state: "local-only" }),
      status({ state: "pushing" }),
    ]) {
      const text = backupRowSubtitle(s, SEED_NOW).toLowerCase();
      expect(text).not.toContain("commit");
      expect(text).not.toContain("push");
      expect(text).not.toContain("repository");
    }
  });

  it("keeps the cloud colour groups", () => {
    expect(cloudTone("idle")).toBe("idle");
    expect(cloudTone("pushing")).toBe("pushing");
    expect(cloudTone("failed")).toBe("failed");
    expect(cloudTone("local-only")).toBe("off");
  });

  it("describes counts, retry timing and large files", () => {
    expect(backedUpCounts(status())).toBe("2 milestones on GitHub");
    expect(backedUpCounts(status({ milestones_backed_up: 0 }))).toBeNull();
    const retry = status({ state: "failed", next_retry_at: "2026-11-05T13:41:00Z" });
    expect(retryHint(retry, SEED_NOW)).toBe("Trying again in 5 min");
    expect(retryHint(status(), SEED_NOW)).toBeNull();
    expect(largeFileNotice({ path: "big-dataset.pdf", bytes: 120_000_000 })).toBe(
      "big-dataset.pdf is too large to back up (120.0 MB)",
    );
  });
});

describe("remote project copy", () => {
  it("describes a repository from GitHub", () => {
    expect(remoteProjectMeta(REMOTE, SEED_NOW)).toBe("Master’s Thesis · Typst · Updated 22 h ago");
    expect(targetPathLabel("/tmp/lena/Thesis/masters-thesis")).toBe("Saves to ~/Thesis/masters-thesis");
  });
});

describe("conflict copy", () => {
  it("names the file and counts paragraphs", () => {
    expect(conflictBannerTitle(CONFLICTS)).toBe("This chapter was also changed on another device.");
    expect(conflictBannerTitle({ ...CONFLICTS, files: [] })).toBe("Changes from another device.");
    expect(conflictBannerTitle({ ...CONFLICTS, files: [...CONFLICTS.files, { ...CONFLICTS.files[0]!, title: "Chapter 4" }] })).toBe(
      "These files were also changed on another device.",
    );
    expect(conflictSheetTitle(CONFLICTS.files[0]!, 2)).toBe("Chapter 3 changed in two places");
    expect(conflictBannerMeta(CONFLICTS)).toBe("1 file · 2 paragraphs");
    expect(conflictFileSubtitle(CONFLICTS.files[0]!)).toBe("Chapter 3 · 2 paragraphs");
    expect(resolveToastTitle(CONFLICTS.files[0]!, "keep-mine")).toBe("Kept your version of “Chapter 3”");
    expect(resolveToastTitle(CONFLICTS.files[0]!, "keep-theirs")).toBe("Kept the other device’s version of “Chapter 3”");
    expect(resolveToastTitle(CONFLICTS.files[0]!, "keep-both")).toBe("Kept both versions of “Chapter 3”");
  });

  it("formats when each side changed", () => {
    const now = new Date(2026, 10, 5, 14, 36);
    const today = new Date(2026, 10, 5, 12, 52);
    const yesterday = new Date(2026, 10, 4, 14, 52);
    const earlier = new Date(2026, 10, 1, 9, 41);
    expect(shortWhen(today.toISOString(), now)).toBe("today, 12:52");
    expect(shortWhen(yesterday.toISOString(), now)).toBe("yesterday, 14:52");
    expect(shortWhen(earlier.toISOString(), now)).toBe("1 Nov, 09:41");
    expect(shortWhen("not-a-date", now)).toBe("");
  });
});
