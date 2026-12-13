import { describe, expect, it } from "vitest";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { tokens } from "../src/design/tokens";

const root = fileURLToPath(new URL("..", import.meta.url));

/** Every file under `dir` with the hash of its bytes. */
function hashes(dir: string): Record<string, string> {
  const out: Record<string, string> = {};
  const walk = (d: string) => {
    for (const name of readdirSync(d)) {
      const path = join(d, name);
      if (statSync(path).isDirectory()) walk(path);
      else out[relative(dir, path)] = createHash("sha256").update(readFileSync(path)).digest("hex");
    }
  };
  walk(dir);
  return out;
}

async function buildTo(outDir: string): Promise<void> {
  await build({ root, logLevel: "silent", build: { outDir, emptyOutDir: true } });
}

describe("the built app", () => {
  // verifies: REQ-WEB-0004.S1
  it("is the same files, byte for byte, from one build to the next", async () => {
    const first = mkdtempSync(join(tmpdir(), "oxispec-web-a-"));
    const second = mkdtempSync(join(tmpdir(), "oxispec-web-b-"));
    await buildTo(first);
    await buildTo(second);
    const a = hashes(first);
    expect(Object.keys(a)).toContain("index.html");
    expect(Object.keys(a).some((f) => f.endsWith(".js"))).toBe(true);
    expect(Object.keys(a).some((f) => f.endsWith(".css"))).toBe(true);
    expect(hashes(second)).toEqual(a);
  });
});

describe("the list of the design system", () => {
  // verifies: REQ-WEB-0021.S1
  it("has every token and the shipped themes, and is the same from one build to the next", async () => {
    const first = mkdtempSync(join(tmpdir(), "oxispec-design-a-"));
    const second = mkdtempSync(join(tmpdir(), "oxispec-design-b-"));
    await buildTo(first);
    await buildTo(second);
    const text = readFileSync(join(first, "design/tokens.json"), "utf8");
    expect(readFileSync(join(second, "design/tokens.json"), "utf8")).toBe(text);
    const list = JSON.parse(text) as {
      tokens: { name: string; layer: string; value: string; purpose: string }[];
      themes: Record<string, { mode: string; values: Record<string, string> }>;
    };
    expect(list.tokens).toEqual(tokens);
    expect(list.tokens.every((t) => t.purpose !== "")).toBe(true);
    expect(Object.keys(list.themes)).toEqual(["light", "dark"]);
    expect(list.themes.dark?.mode).toBe("dark");
    expect(list.themes.light?.values["--surface"]).toBe("var(--palette-gray-0)");
    const semantic = tokens.filter((t) => t.layer === "semantic").map((t) => t.name);
    for (const theme of Object.values(list.themes)) expect(Object.keys(theme.values)).toEqual(semantic);
  });
});
