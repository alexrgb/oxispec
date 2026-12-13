// Assembles the package of the design system, `@oxispec/design`, into a folder: the tokens and
// the shipped themes, the components with their styles and stories, the base styles, the list of
// tokens as JSON, and the command that opens the stories in a theme. Run with
// `npm run build:design`; the folder is `dist-design`, which is not committed.
//
// spec: REQ-WEB-0024

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));

/** The version of oxispec, which the package has too. */
export function oxispecVersion(): string {
  const text = readFileSync(join(root, "..", "Cargo.toml"), "utf8");
  const found = /^version\s*=\s*"([^"]+)"/m.exec(text);
  if (!found?.[1]) throw new Error("no version in Cargo.toml");
  return found[1];
}

const isShipped = (name: string) => !/\.test\.tsx?$/.test(name);

/** The names of the components: a file of `src/components` that is a component, not a story. */
function componentNames(): string[] {
  return readdirSync(join(root, "src/components"))
    .filter((f) => /^[A-Z]\w*\.tsx$/.test(f) && !f.includes(".stories.") && isShipped(f))
    .map((f) => f.replace(/\.tsx$/, ""))
    .sort();
}

/** Builds the package into `out` (emptied first) and returns the folder. */
export function buildDesignPackage(out: string): string {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, "src/design"), { recursive: true });

  const copy = (from: string, to: string) =>
    cpSync(join(root, from), join(out, to), { recursive: true, filter: (src) => isShipped(src) });
  copy("src/components", "src/components");
  copy("src/themes", "src/themes");
  copy("src/design/tokens.css", "src/design/tokens.css");
  copy("src/design/parse.ts", "src/design/parse.ts");
  copy("src/searchData.ts", "src/searchData.ts");
  copy("src/api.ts", "src/api.ts");
  copy("design-package/base.css", "base.css");
  copy("design-package/bin", "bin");
  copy("design-package/ladle", "ladle");
  copy("design-package/README.md", "README.md");
  copy("../LICENSE-MIT", "LICENSE-MIT");
  copy("../LICENSE-APACHE", "LICENSE-APACHE");

  // The list of tokens is the one that the build of the app writes; it is built first if needed.
  const list = join(root, "../crates/oxispec-cli/assets/web/design/tokens.json");
  if (!existsSync(list)) throw new Error("run `npm run build` first: there is no design/tokens.json");
  cpSync(list, join(out, "tokens.json"));

  const names = componentNames();
  const index = [
    "// The components of the design system. Import `@oxispec/design/base.css` once.",
    ...names.map((n) => `export * from "./components/${n}";`),
    "",
  ].join("\n");
  writeFileSync(join(out, "src/index.ts"), index);

  const app = JSON.parse(readFileSync(join(root, "package.json"), "utf8")) as {
    dependencies: Record<string, string>;
    devDependencies: Record<string, string>;
  };
  const manifest = {
    name: "@oxispec/design",
    version: oxispecVersion(),
    description: "The design system of the OxiSpec web app: tokens, themes, React components, and a preview of them in a theme.",
    license: "MIT OR Apache-2.0",
    repository: { type: "git", url: "git+https://github.com/alexrgb/oxispec.git", directory: "web" },
    homepage: "https://github.com/alexrgb/oxispec",
    type: "module",
    publishConfig: { access: "public" },
    bin: { "oxispec-design": "bin/oxispec-design.mjs" },
    exports: {
      ".": "./src/index.ts",
      "./base.css": "./base.css",
      "./tokens.css": "./src/design/tokens.css",
      "./tokens.json": "./tokens.json",
      "./themes/*": "./src/themes/*",
      "./components/*": "./src/components/*",
    },
    files: ["src", "bin", "ladle", "base.css", "tokens.json", "README.md", "LICENSE-MIT", "LICENSE-APACHE"],
    peerDependencies: { react: "^19.0.0", "react-dom": "^19.0.0" },
    dependencies: {
      "@ladle/react": app.devDependencies["@ladle/react"],
      "react-markdown": app.dependencies["react-markdown"],
      "remark-gfm": app.dependencies["remark-gfm"],
    },
  };
  writeFileSync(join(out, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  return out;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const out = buildDesignPackage(join(root, "dist-design"));
  console.log(`the package of the design system is in ${out}`);
}
