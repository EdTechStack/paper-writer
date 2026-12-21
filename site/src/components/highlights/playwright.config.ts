import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

const siteDir = fileURLToPath(new URL("../../..", import.meta.url));
const outputDir = fileURLToPath(new URL("../../../../.context/07b/playwright-highlights", import.meta.url));
const port = Number(process.env.SITE_PORT ?? 4399);
const baseURL = `http://localhost:${port}`;
const appURL = `${baseURL}/paper-writer/`;

export default defineConfig({
  testDir: ".",
  outputDir,
  testMatch: "*.spec.ts",
  fullyParallel: false,
  workers: 1,
  timeout: 90_000,
  reporter: "list",
  use: { baseURL },
  webServer: {
    command: `pnpm build && pnpm exec astro preview --port ${port} --ignore-lock`,
    cwd: siteDir,
    url: appURL,
    reuseExistingServer: true,
    timeout: 120_000,
  },
});
