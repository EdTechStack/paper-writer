import { describe, expect, it } from "vitest";
import { cloudService, joinNative, nativeName } from "./paths";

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
});
