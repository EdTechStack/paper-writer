/**
 * Where `@` may open the citation picker in LaTeX (D5): prose only — never in
 * a `%` comment, math, `\verb`, or a verbatim-like environment. Also finds the
 * key being typed inside `\autocite{…}` / `\citep{…}` so the same picker can
 * complete there. Pure; the provider and the tests use it.
 */

/** Environments whose body is not LaTeX prose. */
const VERBATIM_ENVS = ["verbatim", "verbatim*", "lstlisting", "minted", "comment"] as const;

/** The last `\begin{…}`/`\end{…}` state of `env` before `offset`. */
function inVerbatim(text: string, offset: number): boolean {
  const before = text.slice(0, offset);
  return VERBATIM_ENVS.some((env) => {
    const open = Math.max(before.lastIndexOf(`\\begin{${env}}`), before.lastIndexOf(`\\begin{${env}}[`));
    const close = before.lastIndexOf(`\\end{${env}}`);
    return open > close;
  });
}

/**
 * True when `offset` sits in LaTeX prose. Escaped delimiters (`\$`, `\%`) and
 * comments are handled; display math (`$$`, `\[`) and inline math (`$`, `\(`)
 * close only with their own delimiter.
 */
export function latexProseAt(text: string, offset: number): boolean {
  if (inVerbatim(text, offset)) return false;
  let math: string | null = null;
  let i = 0;
  const end = Math.min(offset, text.length);
  while (i < end) {
    const c = text[i]!;
    if (c === "\\") {
      const next = text[i + 1];
      if (next === undefined) break;
      if (next === "(" || next === "[") {
        math = next === "(" ? "\\)" : "\\]";
        i += 2;
        continue;
      }
      if (next === ")" || next === "]") {
        if (math === `\\${next}`) math = null;
        i += 2;
        continue;
      }
      if (next === "v" && text.startsWith("\\verb", i)) {
        // `\verb|…|` / `\verb*|…|`: skip to the delimiter after the command.
        let j = i + 5;
        if (text[j] === "*") j++;
        const delim = text[j];
        if (delim && !/\s/.test(delim)) {
          const close = text.indexOf(delim, j + 1);
          if (close < 0) return false;
          if (offset <= close) return false;
          i = close + 1;
          continue;
        }
      }
      i += 2; // Any other escaped character is literal.
      continue;
    }
    if (c === "%") {
      // A comment runs to the end of the line.
      const nl = text.indexOf("\n", i);
      if (nl < 0 || offset <= nl) return false;
      i = nl + 1;
      continue;
    }
    if (!math && c === "$") {
      math = text[i + 1] === "$" ? "$$" : "$";
      i += math === "$$" ? 2 : 1;
      continue;
    }
    if (math && (c === "$" || (c === "\\" && end > i + 1))) {
      if (math === "$$" && text.startsWith("$$", i)) {
        math = null;
        i += 2;
        continue;
      }
      if (math === "$" && c === "$") {
        math = null;
        i += 1;
        continue;
      }
    }
    i += 1;
  }
  return math === null;
}

export type CiteCommandContext = {
  /** The command name without the backslash, e.g. `autocite`. */
  command: string;
  /** UTF-16 start of the key being typed (after the last `{` or `,`). */
  from: number;
  /** The typed key prefix. */
  query: string;
};

/**
 * The citation command being typed, when the cursor is inside its key
 * argument: `\autocite{a,b|` → `{ command: "autocite", from, query: "b" }`.
 * Long form (`\autocite[p.~3]{…}`) and starred commands are supported.
 */
export function citationCommandAt(lineBefore: string): CiteCommandContext | null {
  const m = /\\([A-Za-z]*cite[A-Za-z]*\*?)(?:\[[^\]]*\])*\{([^}]*)$/.exec(lineBefore);
  if (!m) return null;
  const raw = m[2]!;
  const comma = raw.lastIndexOf(",");
  const tail = comma >= 0 ? raw.slice(comma + 1) : raw;
  const leading = /^\s*/.exec(tail)![0].length;
  const query = tail.slice(leading);
  return { command: m[1]!, from: lineBefore.length - query.length, query };
}

/** `@key` typed in prose, or `null` (the picker only opens on a real trigger). */
export const AT_TRIGGER = /(?:^|[^\w@])@([\w:.-]*)$/u;

export function atCiteQuery(lineBefore: string): string | null {
  const m = AT_TRIGGER.exec(lineBefore);
  return m ? m[1]! : null;
}
