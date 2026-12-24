import { describe, expect, it } from "vitest";
import { cloudService, joinNative, nativeName } from "./paths";
import { isLinux } from "./platform";

describe("native paths", () => {
  it("reads both separators", () => {
    expect(nativeName("C:\\Users\\lena\\Downloads\\thesis.zip")).toBe("thesis.zip");
    expect(nativeName("/home/lena/thesis.zip")).toBe("thesis.zip");
    expect(joinNative("C:\\Users\\lena\\Thesis", "rag")).toBe("C:\\Users\\lena\\Thesis\\rag");
    expect(joinNative("~/Thesis", "rag")).toBe("~/Thesis/rag");
  });

  it("finds synced folders", () => {
    expect(cloudService("C:\\Users\\lena\\OneDrive\\Dokumente\\Thesis")).toBe("OneDrive");
    expect(cloudService("C:\\Users\\lena\\OneDrive - Uni Münster\\Thesis")).toBe("OneDrive");
    expect(cloudService("D:\\Dropbox (Privat)\\Thesis")).toBe("Dropbox");
    expect(cloudService("G:\\Meine Ablage\\Thesis")).toBe("Google Drive");
    expect(cloudService("C:\\Users\\lena\\Thesis\\onedrive-notes")).toBeNull();
  });

  it("finds Linux sync folders only when running on Linux", () => {
    const nextcloud = cloudService("/home/lena/Nextcloud/Thesis");
    const insync = cloudService("/home/lena/Insync/Thesis");
    if (isLinux) {
      expect(nextcloud).toBe("Nextcloud");
      expect(insync).toBe("Insync");
    } else {
      // Mac and Windows keep their existing warnings.
      expect(nextcloud).toBeNull();
      expect(insync).toBeNull();
    }
    expect(cloudService("/home/lena/Dropbox/Thesis")).toBe("Dropbox");
    expect(cloudService("/home/lena/Nextcloud-backup/Thesis")).toBeNull();
  });
});
