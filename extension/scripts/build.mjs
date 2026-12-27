import { build } from "vite";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");
const repoRoot = resolve(root, "..");

function appVersion() {
  const cargo = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
  const workspace = cargo.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m);
  if (!workspace?.[1]) throw new Error("Cannot read workspace.package.version from Cargo.toml");
  return workspace[1];
}

const KEY =
  "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA0gRkq2t5cOrYtCT6AhE8mQ7n2BHqBHiuiBD7sxVhIlkpM4ZhjCXOscYXVJXJjGOBLBpTpt6FZXdeYRlaGwYCjpDWy5HG6GcPXKP7GHhemp2CGZLttNslg5AV+rkFJ0CFw16+LQYwhOz/h2Y017I3N8CayMgzb8CHBivYd4PACOcEcqDj2aSvsIeU1ry09ICvadz6am5hzoqUIC+LfI1k2j6tF5UwVHh5GbFIJbIgi5dyXdi00AJVtk7otCeV1BsaGnjw6zdo9L4y7xR1u3ZF/5gjAYNnhqSVjoc8PiUkmWJuSAyuoWvQmaOUKdgRmnitbsT84QSgsb2UihQC+hWAkQIDAQAB";

const baseBuild = {
  configFile: false,
  root,
  logLevel: "warn",
  build: {
    outDir: dist,
    target: "es2022",
    sourcemap: false,
    minify: true,
  },
};

// 1. Panel page + its bundled TypeScript/CSS. Clears dist.
await build({
  ...baseBuild,
  base: "./",
  build: {
    ...baseBuild.build,
    emptyOutDir: true,
    rollupOptions: { input: resolve(root, "panel.html") },
  },
});

// 2. Background service worker as a classic script (no ES module needed in Search).
await build({
  ...baseBuild,
  build: {
    ...baseBuild.build,
    emptyOutDir: false,
    lib: {
      entry: resolve(root, "src/background.ts"),
      formats: ["iife"],
      name: "paperWriterBackground",
      fileName: () => "background.js",
    },
  },
});

// 3. Page functions in their own bundle. The built-code test runs these through new Function.
await build({
  ...baseBuild,
  build: {
    ...baseBuild.build,
    emptyOutDir: false,
    lib: {
      entry: resolve(root, "src/page.ts"),
      formats: ["es"],
      fileName: () => "page.js",
    },
  },
});

// Icons belong to slice `panel` (extension/icons/icon{16,32,48,128}.png). Until they exist,
// the build writes a plain blue fallback so the dist folder still loads and the action works.
function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let i = 0; i < 8; i++) crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

function fallbackPng(size) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8;
  header[9] = 6;
  const row = Buffer.alloc(1 + size * 4);
  row[0] = 0;
  for (let x = 0; x < size; x++) {
    const i = 1 + x * 4;
    row[i] = 10;
    row[i + 1] = 124;
    row[i + 2] = 255;
    row[i + 3] = 255;
  }
  const raw = Buffer.concat(Array.from({ length: size }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk("IHDR", header),
    pngChunk("IDAT", deflateSync(raw)),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

const iconSizes = [16, 32, 48, 128];
const icons = {};
mkdirSync(join(dist, "icons"), { recursive: true });
for (const size of iconSizes) {
  const source = join(root, "icons", `icon${size}.png`);
  const target = join(dist, "icons", `icon${size}.png`);
  writeFileSync(target, existsSync(source) ? readFileSync(source) : fallbackPng(size));
  icons[String(size)] = `icons/icon${size}.png`;
}

const manifest = {
  manifest_version: 3,
  name: "Paper Writer",
  version: appVersion(),
  description: "Save the paper you are looking at to Paper Writer.",
  key: KEY,
  minimum_chrome_version: "116",
  permissions: ["activeTab", "scripting", "sidePanel", "storage", "nativeMessaging"],
  host_permissions: ["https://*/*", "http://*/*"],
  background: { service_worker: "background.js" },
  action: { default_title: "Save to Paper Writer", default_icon: icons },
  icons,
  commands: {
    _execute_action: { suggested_key: { default: "Alt+Shift+P" } },
  },
  side_panel: { default_path: "panel.html" },
};

writeFileSync(join(dist, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(`extension built: ${dist} (version ${manifest.version})`);
