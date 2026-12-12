import { describe, expect, it } from "vitest";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import tokensCss from "./tokens.css?raw";
import { parseTokens, requiredTokens, tokens } from "./tokens";
import {
  STORAGE_KEY,
  chooseTheme,
  chosenTheme,
  currentTheme,
  shippedThemes,
  type Store,
} from "./themes";
import { checkProject, checkStyles } from "../../scripts/check-styles";

function memory(initial: Record<string, string> = {}): Store & { data: Map<string, string> } {
  const data = new Map(Object.entries(initial));
  return {
    data,
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, v) => void data.set(k, v),
    removeItem: (k) => void data.delete(k),
  };
}

describe("the check on styles", () => {
  // verifies: REQ-WEB-0001.S1
  it("fails on a value written in a component and names the file, the line and the value", () => {
    const css = [
      ".a {",
      "  color: #fff;",
      "  padding: 8px;",
      "  background: rgb(0 0 0 / 50%);",
      "  border: 1px solid red;",
      "  font-family: Arial, sans-serif;",
      "  box-shadow: 0 1px 2px black;",
      "  transition: color 120ms;",
      "  font-weight: 600;",
      "  margin: var(--space-2, 4px);",
      "}",
    ].join("\n");
    const found = checkStyles(css, "components/a.css");
    expect(found.map((v) => [v.line, v.property])).toEqual([
      [2, "color"],
      [3, "padding"],
      [4, "background"],
      [5, "border"],
      [6, "font-family"],
      [7, "box-shadow"],
      [8, "transition"],
      [9, "font-weight"],
      [10, "margin"],
    ]);
    expect(found[0]).toMatchObject({ file: "components/a.css", value: "#fff" });
  });

  // verifies: REQ-WEB-0001.S1
  it("passes a style that uses only tokens, zero, none, inherit, numbers and percentages", () => {
    const css = [
      '[data-ui="x"] a:hover, .b::before {',
      "  color: var(--text);",
      "  padding: 0 var(--space-2);",
      "  margin: calc(var(--space-1) * -1);",
      "  box-shadow: none;",
      "  font: inherit;",
      "  width: 100%;",
      "  opacity: 0.5;",
      "  z-index: 2;",
      "  background: color-mix(in srgb, var(--accent) 12%, transparent);",
      "  transition: color var(--motion-fast) var(--motion-easing);",
      '  content: "/";',
      "}",
      "/* color: #fff; padding: 8px; */",
      "@media (min-width: 40rem) { .c { color: var(--text); } }",
    ].join("\n");
    expect(checkStyles(css, "a.css")).toEqual([]);
  });

  // verifies: REQ-WEB-0001.S2
  it("leaves the file of tokens and the files of themes to hold values", () => {
    const src = mkdtempSync(join(tmpdir(), "oxispec-web-"));
    mkdirSync(join(src, "design"), { recursive: true });
    mkdirSync(join(src, "themes", "mine"), { recursive: true });
    mkdirSync(join(src, "components"), { recursive: true });
    writeFileSync(join(src, "design", "tokens.css"), ":root { --x: #fff; --y: 8px; }\n");
    writeFileSync(join(src, "themes", "mine", "theme.css"), ":root { --surface: #000; }\n");
    writeFileSync(join(src, "components", "a.css"), ".a {\n  color: #fff;\n}\n");
    const found = checkProject(src);
    expect(found).toHaveLength(1);
    expect(found[0]).toMatchObject({ file: "components/a.css", line: 2 });
  });

  // verifies: REQ-WEB-0001.S2
  it("has the styles of the app clean, and a purpose for every token", () => {
    expect(checkProject(fileURLToPath(new URL("..", import.meta.url)))).toEqual([]);
    expect(tokens.length).toBeGreaterThan(40);
    for (const token of parseTokens(tokensCss)) {
      expect(token.purpose, token.name).not.toBe("");
    }
    expect(new Set(tokens.map((t) => t.name)).size).toBe(tokens.length);
    expect(tokens.some((t) => t.layer === "basic")).toBe(true);
    expect(requiredTokens.length).toBeGreaterThan(10);
  });
});

describe("themes", () => {
  // verifies: REQ-WEB-0002.S1
  it("sets every required token under the selector of its own name", () => {
    expect(shippedThemes.map((t) => [t.name, t.mode])).toEqual([
      ["light", "light"],
      ["dark", "dark"],
    ]);
    for (const theme of shippedThemes) {
      expect(theme.css).toContain(`:root[data-theme="${theme.name}"]`);
      for (const name of requiredTokens) {
        expect(theme.css, `${theme.name} sets ${name}`).toMatch(new RegExp(`${name}:`));
      }
    }
  });

  // verifies: REQ-WEB-0002.S2
  it("follows the system until the reader chooses, and keeps the choice", () => {
    const store = memory();
    expect(currentTheme(store, false)).toBe("light");
    expect(currentTheme(store, true)).toBe("dark");
    expect(chosenTheme(store)).toBeNull();

    chooseTheme(store, "dark");
    expect(store.data.get(STORAGE_KEY)).toBe("dark");
    // The next visit, on a system that is light.
    expect(currentTheme(store, false)).toBe("dark");
    expect(chosenTheme(store)).toBe("dark");

    chooseTheme(store, null);
    expect(currentTheme(store, false)).toBe("light");

    // A stored name that is no theme is ignored.
    const odd = memory({ [STORAGE_KEY]: "neon" });
    expect(currentTheme(odd, true)).toBe("dark");
    expect(chosenTheme(odd)).toBeNull();
  });
});
