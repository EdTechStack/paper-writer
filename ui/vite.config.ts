import { defineConfig } from "vitest/config";
import solid from "vite-plugin-solid";
import { fileURLToPath, URL } from "node:url";
import { createReadStream, readdirSync, statSync } from "node:fs";
import { createGzip } from "node:zlib";
import { join } from "node:path";

/**
 * Overview §9: the UI bundle stays ≤ 1.2 MB gzipped. Fails `vite build` (and so
 * the release job) instead of letting the bundle creep silently.
 */
const BUNDLE_LIMIT_GZ = 1.2 * 1024 * 1024;

function gzBytes(file: string): Promise<number> {
  return new Promise((resolve, reject) => {
    let bytes = 0;
    createReadStream(file)
      .pipe(createGzip())
      .on("data", (c: Buffer) => (bytes += c.length))
      .on("end", () => resolve(bytes))
      .on("error", reject);
  });
}

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name);
    return statSync(p).isDirectory() ? walk(p) : /\.(js|css|html)$/.test(p) ? [p] : [];
  });
}

function bundleBudget() {
  return {
    name: "tw-bundle-budget",
    apply: "build" as const,
    async closeBundle() {
      const dir = fileURLToPath(new URL("./dist", import.meta.url));
      let total = 0;
      for (const file of walk(dir)) total += await gzBytes(file);
      const mb = total / 1024 / 1024;
      console.log(`ui bundle: ${mb.toFixed(2)} MB gz (budget 1.20 MB)`);
      if (total > BUNDLE_LIMIT_GZ) throw new Error(`UI bundle ${mb.toFixed(2)} MB gz exceeds 1.2 MB (overview §9)`);
    },
  };
}

// Tauri expects a fixed port and no clearing of the terminal.
export default defineConfig({
  plugins: [solid(), bundleBudget()],
  resolve: {
    alias: { "~": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  clearScreen: false,
  server: { port: Number(process.env.TW_DEV_PORT ?? 1420), strictPort: true, watch: { ignored: ["**/crates/**", "**/target/**"] } },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "safari17",
    cssMinify: true,
    sourcemap: false,
    // Route chunks are split by dynamic imports; keep the entry lean.
    chunkSizeWarningLimit: 400,
  },
  test: {
    environment: "jsdom",
    // Tests read as the Mac app; Windows cases stub this (`shell/__tests__/keyboardMap.pc.test.ts`).
    env: { VITE_TW_PLATFORM: "mac" },
    globals: true,
    setupFiles: ["./vitest.setup.ts"],
    server: { deps: { inline: [/solid-js/] } },
  },
});
