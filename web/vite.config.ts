import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { readFileSync } from "node:fs";
import { parseTokens } from "./src/design/parse.ts";

// spec: REQ-WEB-0021
/** Writes `design/tokens.json`: the tokens and the shipped themes, for programs that make themes. */
function designList() {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
  return {
    name: "oxispec-design-list",
    generateBundle(this: { emitFile(file: { type: "asset"; fileName: string; source: string }): void }) {
      const tokens = parseTokens(read("./src/design/tokens.css"));
      const themes: Record<string, { mode: string; values: Record<string, string> }> = {};
      for (const name of ["light", "dark"]) {
        const info = JSON.parse(read(`./src/themes/${name}/theme.json`)) as { mode: string };
        const values: Record<string, string> = {};
        for (const m of read(`./src/themes/${name}/theme.css`).matchAll(/^\s*(--[\w-]+)\s*:\s*(.+?);\s*$/gm)) {
          values[m[1] ?? ""] = m[2] ?? "";
        }
        themes[name] = { mode: info.mode, values };
      }
      const source = `${JSON.stringify({ schema_version: 1, tokens, themes }, null, 2)}\n`;
      this.emitFile({ type: "asset", fileName: "design/tokens.json", source });
    },
  };
}

// spec: REQ-WEB-0004
// The built app goes into the crate that carries it in the binary. The files are committed, and
// CI fails when a build of the sources differs from them.
export default defineConfig({
  base: "./",
  plugins: [react(), designList()],
  build: {
    outDir: "../crates/oxispec-cli/assets/web",
    emptyOutDir: true,
    sourcemap: false,
  },
  test: {
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.ts"],
    testTimeout: 60000,
    // The tests read the styles as text (`?raw`), so they are not replaced by nothing.
    css: true,
  },
});
