/** Reads ROADMAP.md from the repo root at build time (Astro runs with cwd = site/). */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

export const ROADMAP_PATH = resolve(process.cwd(), "../ROADMAP.md");

export function readRoadmap(): string {
  return readFileSync(ROADMAP_PATH, "utf8");
}
