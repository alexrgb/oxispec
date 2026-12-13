import { describe, expect, it } from "vitest";
import { existsSync, mkdtempSync, readFileSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { buildDesignPackage, oxispecVersion } from "./build-design.ts";

/** Every file under `dir`, as paths relative to it. */
function files(dir: string): string[] {
  const out: string[] = [];
  const walk = (d: string) => {
    for (const name of readdirSync(d)) {
      const path = join(d, name);
      if (statSync(path).isDirectory()) walk(path);
      else out.push(relative(dir, path));
    }
  };
  walk(dir);
  return out.sort();
}

const out = buildDesignPackage(mkdtempSync(join(tmpdir(), "oxispec-design-pkg-")));
const manifest = JSON.parse(readFileSync(join(out, "package.json"), "utf8")) as {
  name: string;
  version: string;
  publishConfig: { access: string };
  bin: Record<string, string>;
  dependencies: Record<string, string>;
  peerDependencies: Record<string, string>;
};

describe("the package of the design system", () => {
  // verifies: REQ-WEB-0024.S1
  it("has the name, the version of oxispec, public access, the command, the list and the components", () => {
    expect(manifest.name).toBe("@oxispec/design");
    expect(manifest.version).toBe(oxispecVersion());
    expect(manifest.publishConfig.access).toBe("public");
    expect(manifest.bin["oxispec-design"]).toBe("bin/oxispec-design.mjs");
    expect(existsSync(join(out, manifest.bin["oxispec-design"] ?? "-"))).toBe(true);

    const list = JSON.parse(readFileSync(join(out, "tokens.json"), "utf8")) as { tokens: unknown[] };
    const built = readFileSync(
      join(dirname(import.meta.dirname), "../crates/oxispec-cli/assets/web/design/tokens.json"),
      "utf8",
    );
    expect(readFileSync(join(out, "tokens.json"), "utf8")).toBe(built);
    expect(list.tokens.length).toBeGreaterThan(50);

    const index = readFileSync(join(out, "src/index.ts"), "utf8");
    for (const name of ["Button", "Tag", "Tree", "Tabs", "Markdown", "Select"]) {
      expect(index).toContain(`./components/${name}"`);
    }
    for (const must of ["base.css", "src/design/tokens.css", "src/themes/light/theme.css", "src/themes/dark/theme.css"]) {
      expect(files(out)).toContain(must);
    }
    expect(files(out).filter((f) => /\.test\.tsx?$/.test(f))).toEqual([]);
  });

  // verifies: REQ-WEB-0024.S2
  it("has every file that it imports, or a dependency for it", () => {
    const declared = new Set([...Object.keys(manifest.dependencies), ...Object.keys(manifest.peerDependencies)]);
    const missing: string[] = [];
    for (const file of files(out).filter((f) => /^(src|ladle)\/.*\.(tsx?|css)$/.test(f) || f === "base.css")) {
      const text = readFileSync(join(out, file), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
      const specs = [
        ...text.matchAll(/(?:from|import)\s+["']([^"']+)["']/g),
        ...text.matchAll(/@import\s+["']([^"']+)["']/g),
      ].map((m) => m[1] ?? "");
      for (const spec of specs) {
        if (spec.startsWith(".")) {
          const base = resolve(dirname(join(out, file)), spec);
          const found = ["", ".ts", ".tsx", ".css", ".json", "/index.ts"].some(
            (ext) => existsSync(base + ext) && statSync(base + ext).isFile(),
          );
          // The files of `ladle/` are copied into `.ladle/` and read `../base.css` from there.
          const fromLadle = file.startsWith("ladle/") && existsSync(resolve(out, spec.replace(/^\.\.\//, "")));
          if (!found && !fromLadle) missing.push(`${file}: ${spec}`);
        } else if (!spec.endsWith(".css") || spec !== "oxispec-user-theme.css") {
          const pkg = spec.startsWith("@") ? spec.split("/").slice(0, 2).join("/") : spec.split("/")[0] ?? "";
          if (!declared.has(pkg) && !pkg.startsWith("node:")) missing.push(`${file}: ${spec}`);
        }
      }
    }
    expect(missing).toEqual([]);
  });
});
