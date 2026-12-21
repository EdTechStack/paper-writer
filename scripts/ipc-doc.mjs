#!/usr/bin/env node
/**
 * Print the IPC command list from the generated bindings, grouped by domain.
 * Used for `docs/ARCHITECTURE.md`; never edit the binding file by hand.
 *
 *   node scripts/ipc-doc.mjs
 */
import { readFileSync } from "node:fs";

const file = new URL("../ui/src/ipc/bindings.ts", import.meta.url);
const text = readFileSync(file, "utf8");
const start = text.indexOf("export const commands = {");
const end = text.indexOf("/** Events */");
if (start < 0 || end < 0) throw new Error("commands block not found in ui/src/ipc/bindings.ts");

const entries = [];
const line = /^\t([A-Za-z0-9]+):[^\n]*__TAURI_INVOKE\("([a-z0-9_]+)"/gm;
for (const match of text.slice(start, end).matchAll(line)) {
  entries.push({ binding: match[1], command: match[2] });
}
if (entries.length < 100) throw new Error(`only ${entries.length} commands parsed`);

const groups = new Map();
for (const { binding, command } of entries) {
  const domain = command.split("_")[0];
  if (!groups.has(domain)) groups.set(domain, []);
  groups.get(domain).push({ binding, command });
}

const order = [
  "app", "settings", "profile", "projects", "components", "templates", "write", "doc", "engine",
  "outline", "frontmatter", "files", "spell", "export", "bib", "library", "reading", "highlights",
  "paper", "citations", "cite", "reader", "import", "notes", "note", "palette", "history", "diff",
  "vcs", "sync", "backup", "github", "overleaf", "adopt", "latex", "updater", "help", "crash",
  "recovery", "pdf", "ui", "dev",
];
const rank = (name) => {
  const at = order.indexOf(name);
  return at < 0 ? order.length : at;
};

const names = [...groups.keys()].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
for (const domain of names) {
  const commands = groups.get(domain).sort((a, b) => a.command.localeCompare(b.command));
  const list = commands.map((c) => `\`${c.command}\``).join(", ");
  console.log(`**${domain}** — ${list}\n`);
}
console.log(`${entries.length} commands in ${names.length} domains.`);
