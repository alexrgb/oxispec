import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// spec: REQ-WEB-0004
// The built app goes into the crate that carries it in the binary. The files are committed, and
// CI fails when a build of the sources differs from them.
export default defineConfig({
  base: "./",
  plugins: [react()],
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
