import { build } from "vite";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "dist");
const repoRoot = resolve(root, "..");

function appVersion() {
  const cargo = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
  const workspace = cargo.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m);
  if (!workspace?.[1]) throw new Error("Cannot read workspace.package.version from Cargo.toml");
  return workspace[1];
}

function extensionKey() {
  const ids = readFileSync(join(repoRoot, "crates/browser/src/ids.rs"), "utf8");
  const match = ids.match(/pub const EXTENSION_KEY: &str = "([^"]+)";/);
  if (!match?.[1]) throw new Error("Cannot read EXTENSION_KEY from crates/browser/src/ids.rs");
  return match[1];
}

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

// 4. Design tokens and fonts, copied from ui/src/design and ui/public/fonts.
const designDir = join(repoRoot, "ui/src/design");
const publicFonts = join(repoRoot, "ui/public/fonts");
mkdirSync(join(dist, "design"), { recursive: true });
mkdirSync(join(dist, "fonts"), { recursive: true });
for (const name of ["tokens.css", "typography.css"]) {
  const source = join(designDir, name);
  if (!existsSync(source)) throw new Error(`Missing design file: ${source}`);
  copyFileSync(source, join(dist, "design", name));
}
for (const name of [
  "DMSans.woff2",
  "DMSans-Italic.woff2",
  "JetBrainsMono-Regular.woff2",
  "JetBrainsMono-Bold.woff2",
  "LICENSE-DMSans.txt",
  "LICENSE-JetBrainsMono.txt",
  "VERSIONS.txt",
]) {
  const source = join(publicFonts, name);
  if (!existsSync(source)) throw new Error(`Missing font file: ${source}`);
  copyFileSync(source, join(dist, "fonts", name));
}

// 5. Icons: exact PNGs made from the approved SVGs. A missing icon fails the build.
const iconSizes = [16, 32, 48, 128];
const icons = {};
mkdirSync(join(dist, "icons"), { recursive: true });
for (const size of iconSizes) {
  const source = join(root, "icons", `icon${size}.png`);
  if (!existsSync(source)) throw new Error(`Missing extension icon: ${source}`);
  const bytes = readFileSync(source);
  const isPng =
    bytes.length >= 24 &&
    bytes[0] === 0x89 &&
    bytes[1] === 0x50 &&
    bytes[2] === 0x4e &&
    bytes[3] === 0x47;
  if (!isPng || bytes.readUInt32BE(16) !== size || bytes.readUInt32BE(20) !== size) {
    throw new Error(`Extension icon icon${size}.png must be a ${size}x${size} PNG`);
  }
  const target = join(dist, "icons", `icon${size}.png`);
  copyFileSync(source, target);
  icons[String(size)] = `icons/icon${size}.png`;
}

const manifest = {
  manifest_version: 3,
  name: "Paper Writer",
  version: appVersion(),
  description: "Save the paper you are looking at to Paper Writer.",
  key: extensionKey(),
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
