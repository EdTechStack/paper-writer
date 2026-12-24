import { describe, expect, it } from "vitest";
import { CUSTOM_SCHEMES, rewriteSchemeUrl, schemeUrl } from "./scheme";

describe("custom scheme URLs", () => {
  it("uses custom schemes in WebKit and http://<scheme>.localhost in WebView2", () => {
    for (const scheme of CUSTOM_SCHEMES) {
      expect(schemeUrl(scheme, "a/b.png", false)).toBe(`${scheme}://a/b.png`);
      expect(schemeUrl(scheme, "/a/b.png", true)).toBe(`http://${scheme}.localhost/a/b.png`);
    }
  });

  it("rewrites backend URLs only when http schemes are needed", () => {
    expect(rewriteSchemeUrl("twthumb://project/p1?h=2", false)).toBe("twthumb://project/p1?h=2");
    expect(rewriteSchemeUrl("twthumb://project/p1?h=2", true)).toBe("http://twthumb.localhost/project/p1?h=2");
    expect(rewriteSchemeUrl("twfile://p1/figures/a.png", true)).toBe("http://twfile.localhost/p1/figures/a.png");
    expect(rewriteSchemeUrl("https://example.com/a.png", true)).toBe("https://example.com/a.png");
  });
});
