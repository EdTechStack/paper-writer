// Pure argument parser for scripts/snap.mjs (tested in tests/snap-args.test.ts).
// Target syntax:
//   page:/roadmap/            full page (default fullPage)
//   page:/?card=3#section     page query + hash passed to the browser
//   hero@600                  section data-section at page scroll y = 600 (viewport shot)
//   hero                      section scrolled into view (element shot)
// Flags: --width=390 --height=900 --scale=2 --full --viewport

export const DEFAULT_WIDTH = 1440;
export const DEFAULT_HEIGHT = 900;

function positiveNumber(value, name) {
  const n = Number(value);
  if (!Number.isFinite(n) || n <= 0) throw new Error(`snap: bad ${name}: ${value}`);
  return n;
}

function splitTarget(raw) {
  const scrollMatch = raw.match(/^(.*)@(\d+)$/);
  const base = scrollMatch ? scrollMatch[1] : raw;
  const scroll = scrollMatch ? Number(scrollMatch[2]) : null;
  if (!base) throw new Error(`snap: empty target: ${raw}`);
  if (base.startsWith("page:")) {
    const value = base.slice(5);
    if (!value.startsWith("/")) throw new Error(`snap: page target must start with /: ${raw}`);
    return { raw, kind: "page", path: value, section: null, scroll };
  }
  if (!/^[a-z0-9][a-z0-9-]*$/i.test(base)) throw new Error(`snap: bad target: ${raw}`);
  return { raw, kind: "section", path: "/", section: base, scroll };
}

export function parseSnapArgs(argv, env = {}) {
  const options = {
    width: positiveNumber(env.SNAP_WIDTH ?? DEFAULT_WIDTH, "width"),
    height: positiveNumber(env.SNAP_HEIGHT ?? DEFAULT_HEIGHT, "height"),
    scale: positiveNumber(env.SNAP_SCALE ?? 1, "scale"),
    full: false,
    viewport: false,
  };
  const targets = [];
  const args = [...argv];
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === "--full") {
      options.full = true;
      continue;
    }
    if (arg === "--viewport") {
      options.viewport = true;
      continue;
    }
    if (arg.startsWith("--width") || arg.startsWith("--height") || arg.startsWith("--scale")) {
      const eq = arg.indexOf("=");
      const name = (eq >= 0 ? arg.slice(2, eq) : arg.slice(2)).replace(/-/g, "");
      const raw = eq >= 0 ? arg.slice(eq + 1) : args[++i];
      if (raw === undefined) throw new Error(`snap: missing value for ${arg}`);
      if (name !== "width" && name !== "height" && name !== "scale") throw new Error(`snap: unknown flag ${arg}`);
      options[name] = positiveNumber(raw, name);
      continue;
    }
    if (arg.startsWith("-")) throw new Error(`snap: unknown flag ${arg}`);
    const target = splitTarget(arg);
    if (target.scroll === null) {
      const fallback = env.SNAP_SCROLL ? Number(env.SNAP_SCROLL) : null;
      if (fallback !== null && target.kind === "section") {
        if (!Number.isFinite(fallback) || fallback < 0) throw new Error(`snap: bad SNAP_SCROLL: ${env.SNAP_SCROLL}`);
        target.legacyScroll = fallback;
      }
    }
    targets.push(target);
  }
  if (!targets.length) throw new Error("snap: no targets");
  return { options, targets };
}

/** File-safe screenshot base name for a target. */
export function snapName(target) {
  const clean = (s) => s.replace(/^_+|_+$/g, "");
  if (target.kind === "page") {
    const value = target.path;
    const hashAt = value.indexOf("#");
    const queryAt = value.indexOf("?");
    const cut = [hashAt, queryAt].filter((i) => i >= 0).reduce((a, b) => Math.min(a, b), value.length);
    const path = value.slice(0, cut);
    const query = queryAt >= 0 ? value.slice(queryAt + (hashAt > queryAt ? 0 : 1), hashAt > queryAt ? hashAt : undefined) : "";
    const hash = hashAt >= 0 ? value.slice(hashAt + 1) : "";
    const basePath = path === "/" ? "landing" : clean(path.replace(/^\/+|\/+$/g, "").replace(/\//g, "_"));
    let name = `page_${basePath}`;
    if (query) name += `_${clean(query.replace(/[^a-z0-9]+/gi, "_"))}`;
    if (hash) name += `_${clean(hash.replace(/[^a-z0-9]+/gi, "_"))}`;
    if (target.scroll !== null) name += `-s${target.scroll}`;
    return name;
  }
  let name = target.section;
  if (target.scroll !== null) name += `-s${target.scroll}`;
  return name;
}

/** Output suffix for scale and non-default width. */
export function snapSuffix(options) {
  let suffix = "";
  if (options.width !== DEFAULT_WIDTH) suffix += `-w${options.width}`;
  if (options.scale !== 1) suffix += `@${options.scale}x`;
  return suffix;
}
