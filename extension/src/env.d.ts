import type { ChromeApi } from "./chrome";

declare global {
  const chrome: ChromeApi;
}

export {};
