#!/usr/bin/env node
// `oxispec-design preview [THEME_DIR]`: the stories of every component, drawn in a theme.
// THEME_DIR is the folder with `theme.json` and `theme.css`; the default is the current one.
import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const [command, dir = "."] = process.argv.slice(2);

if (command !== "preview") {
  console.error("usage: oxispec-design preview [THEME_DIR]");
  process.exit(2);
}

const themeDir = resolve(dir);
const cssPath = join(themeDir, "theme.css");
const infoPath = join(themeDir, "theme.json");
if (!existsSync(cssPath) || !existsSync(infoPath)) {
  console.error(`${themeDir} has no theme.css and theme.json; make a theme with \`oxispec web theme init NAME\``);
  process.exit(2);
}
let name;
try {
  name = JSON.parse(readFileSync(infoPath, "utf8")).name;
} catch (err) {
  console.error(`${infoPath} is not valid JSON: ${err.message}`);
  process.exit(2);
}
if (typeof name !== "string" || !/^[\w-]+$/.test(name)) {
  console.error(`${infoPath} has no valid "name"`);
  process.exit(2);
}

// Ladle reads its configuration from a folder named `.ladle` in the folder it runs in. The
// package can be read-only (a store of packages), so it runs in a copy, and the copy is in the
// `node_modules` of the theme so that it finds React and the rest where the theme installed them.
const modules = join(themeDir, "node_modules");
if (!existsSync(modules)) {
  console.error(`there is no ${modules}: run \`npm install\` in the theme folder first`);
  process.exit(2);
}
mkdirSync(join(modules, ".cache"), { recursive: true });
const work = mkdtempSync(join(modules, ".cache", "oxispec-design-"));
mkdirSync(join(work, ".ladle"));
cpSync(join(root, "ladle"), join(work, ".ladle"), { recursive: true });
cpSync(join(root, "src"), join(work, "src"), { recursive: true });
cpSync(join(root, "base.css"), join(work, "base.css"));
cpSync(join(root, "package.json"), join(work, "package.json"));
const cleanup = () => rmSync(work, { recursive: true, force: true });

// The package of Ladle is found from where its main file is: its `exports` do not name
// `package.json`.
const require = createRequire(import.meta.url);
let ladleRoot = dirname(require.resolve("@ladle/react"));
while (!existsSync(join(ladleRoot, "package.json")) || JSON.parse(readFileSync(join(ladleRoot, "package.json"), "utf8")).name !== "@ladle/react") {
  const up = dirname(ladleRoot);
  if (up === ladleRoot) throw new Error("@ladle/react is not installed");
  ladleRoot = up;
}
const ladle = join(ladleRoot, "lib/cli/cli.js");
const child = spawn(process.execPath, [ladle, "serve"], {
  cwd: work,
  stdio: "inherit",
  env: { ...process.env, OXISPEC_THEME_CSS: cssPath, VITE_OXISPEC_THEME_NAME: name },
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => child.kill(signal));
child.on("exit", (code) => {
  cleanup();
  process.exit(code ?? 0);
});
