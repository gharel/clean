import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

// Mode « essai » : la fenêtre tourne dans un navigateur ordinaire, avec un faux cœur
// (src/api-simulee.ts) et des mesures anonymisées. Sert aux tests Playwright.
export default defineConfig(({ mode }) => ({
  base: "./",
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022", assetsInlineLimit: 0 },
  resolve: {
    alias:
      mode === "essai"
        ? [{ find: /^\.\/api$/, replacement: fileURLToPath(new URL("./src/api-simulee.ts", import.meta.url)) }]
        : [],
  },
  test: { include: ["src/**/*.test.ts"] },
}));
