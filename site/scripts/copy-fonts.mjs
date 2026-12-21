// The site uses the app's own font files (ui/public/fonts); copied, never fetched from a CDN.
import { cpSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const from = fileURLToPath(new URL("../../ui/public/fonts/", import.meta.url));
const to = fileURLToPath(new URL("../public/fonts/", import.meta.url));
mkdirSync(to, { recursive: true });
cpSync(from, to, { recursive: true });
