import tokensCss from "./tokens.css?raw";
import { parseTokens, type Layer, type Token } from "./parse";

export { parseTokens, type Layer, type Token };

export const tokens: Token[] = parseTokens(tokensCss);

/** The names a theme has to set: the semantic layer. */
export const requiredTokens: string[] = tokens
  .filter((t) => t.layer === "semantic")
  .map((t) => t.name);
