// The check on styles of the design system: the style of a component uses tokens (`var(--...)`)
// and no value of its own. The file of tokens and the files of themes are where values live, so
// they are not checked. Run with `npm run check:styles`.
//
// spec: REQ-WEB-0001

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

export interface Violation {
  file: string;
  line: number;
  property: string;
  value: string;
  reason: string;
}

const COLOUR_NAMES = [
  "white", "black", "red", "green", "blue", "gray", "grey", "yellow", "orange", "purple", "pink",
  "brown", "cyan", "magenta", "silver", "gold", "navy", "teal", "maroon", "olive", "lime", "aqua",
  "fuchsia", "indigo", "violet", "crimson", "coral", "salmon", "tomato", "khaki", "tan",
];
const COLOUR_PROPERTIES = /(color|background|border|outline|fill|stroke|shadow|decoration|caret|accent)/;
const NAME = new RegExp(`(^|[^\\w-])(${COLOUR_NAMES.join("|")})($|[^\\w-])`, "i");
const LENGTH = /(^|[^\w.-])-?\d*\.?\d+(px|rem|em|pt|pc|cm|mm|in|ch|ex|vh|vw|vmin|vmax)\b/i;
const TIME = /(^|[^\w.-])\d*\.?\d+m?s\b/i;
const KEYWORDS = /^(none|inherit|initial|unset|revert|normal|currentcolor|transparent)$/i;

/** The text with comments blanked out, so lines still count the same. */
function blankComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, " "));
}

/** A value with the names of its tokens taken out, leaving only what is written beside them. */
function withoutTokens(value: string): string {
  return value.replace(/var\(\s*--[\w-]+\s*/g, "(");
}

function reasonFor(property: string, value: string): string | null {
  const bare = withoutTokens(value);
  if (/#[0-9a-f]{3,8}\b/i.test(bare)) return "a colour; use a token";
  if (/\b(rgb|rgba|hsl|hsla|hwb|lab|lch|oklab|oklch)\(/i.test(bare)) return "a colour; use a token";
  if (COLOUR_PROPERTIES.test(property) && NAME.test(bare)) return "a colour name; use a token";
  if (/shadow$/.test(property) || property === "filter") {
    if (/^(none|inherit|initial|unset)$/i.test(value.trim())) return null;
    if (/^var\(--[\w-]+\)(\s*,\s*var\(--[\w-]+\))*$/.test(value.trim())) return null;
    return "a shadow; use a token";
  }
  if (property === "font-family" || property === "font") {
    return KEYWORDS.test(value.trim()) || /^var\(--[\w-]+\)$/.test(value.trim())
      ? null
      : "a font; use a token";
  }
  if (property === "font-weight" && !KEYWORDS.test(value.trim()) && !/^var\(/.test(value.trim())) {
    return "a weight; use a token";
  }
  if (LENGTH.test(bare)) return "a length; use a token";
  if (/^(transition|animation)/.test(property) && TIME.test(bare)) return "a time; use a token";
  return null;
}

// spec: REQ-WEB-0001
/** The declarations in the text of one style file that write a value instead of a token. */
export function checkStyles(css: string, file: string): Violation[] {
  const text = blankComments(css);
  const found: Violation[] = [];
  let start = 0;
  let line = 1;
  let firstLine = 0;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i] ?? "";
    if (ch === "\n") {
      line += 1;
      continue;
    }
    const ends = ch === ";" || ch === "{" || ch === "}";
    if (firstLine === 0 && !ends && !/\s/.test(ch)) firstLine = line;
    if (!ends) continue;
    const segment = text.slice(start, i);
    start = i + 1;
    const at = firstLine;
    firstLine = 0;
    // `{` ends a selector or an at-rule, not a declaration.
    if (ch === "{") continue;
    const colon = segment.indexOf(":");
    if (colon < 0) continue;
    const property = segment.slice(0, colon).trim().toLowerCase();
    if (!/^(--)?[a-z][\w-]*$/.test(property)) continue;
    const value = segment.slice(colon + 1).replace(/\s+/g, " ").trim();
    if (value === "") continue;
    // A custom property of a component is a value of its own like any other.
    const reason = reasonFor(property, value);
    if (reason) found.push({ file, line: at, property, value, reason });
  }
  return found;
}

const SKIPPED = ["design" + sep + "tokens.css", "themes" + sep];

/** The style files under `src` that are the styles of components and of the app. */
export function styleFiles(src: string): string[] {
  const out: string[] = [];
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (name.endsWith(".css") && !SKIPPED.some((s) => relative(src, path).startsWith(s))) out.push(path);
    }
  };
  walk(src);
  return out.sort();
}

// spec: REQ-WEB-0001
/** Checks every style file under `src` and returns what it found. */
export function checkProject(src: string): Violation[] {
  return styleFiles(src).flatMap((file) =>
    checkStyles(readFileSync(file, "utf8"), relative(src, file).split(sep).join("/")),
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const src = fileURLToPath(new URL("../src", import.meta.url));
  const found = checkProject(src);
  for (const v of found) {
    console.error(`src/${v.file}:${v.line}: ${v.property}: ${v.value} (${v.reason})`);
  }
  if (found.length > 0) {
    console.error(`${found.length} value(s) written in a style instead of a token`);
    process.exit(1);
  }
  console.log(`styles: ${styleFiles(src).length} files use tokens only`);
}
