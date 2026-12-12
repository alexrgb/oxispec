import tokensCss from "./tokens.css?raw";

export type Layer = "basic" | "semantic";

export interface Token {
  name: string;
  value: string;
  layer: Layer;
  purpose: string;
}

// spec: REQ-WEB-0001
/** The tokens of `tokens.css` with their layer and the line that says what each is for. */
export function parseTokens(css: string): Token[] {
  const tokens: Token[] = [];
  let layer: Layer = "basic";
  let purpose = "";
  for (const line of css.split("\n")) {
    const mark = /\/\*\s*@layer\s+(basic|semantic)\s*\*\//.exec(line);
    if (mark) {
      layer = mark[1] as Layer;
      purpose = "";
      continue;
    }
    const note = /^\s*\/\*\s*(.+?)\s*\*\/\s*$/.exec(line);
    if (note) {
      purpose = note[1] ?? "";
      continue;
    }
    const decl = /^\s*(--[\w-]+)\s*:\s*(.+?);\s*$/.exec(line);
    if (decl) {
      tokens.push({ name: decl[1] ?? "", value: decl[2] ?? "", layer, purpose });
      purpose = "";
    }
  }
  return tokens;
}

export const tokens: Token[] = parseTokens(tokensCss);

/** The names a theme has to set: the semantic layer. */
export const requiredTokens: string[] = tokens
  .filter((t) => t.layer === "semantic")
  .map((t) => t.name);
