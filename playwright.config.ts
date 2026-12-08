import { defineConfig } from "@playwright/test";

// La fenêtre tourne dans Chromium avec le faux cœur (mode « essai ») : aucun accès au disque.
export default defineConfig({
  testDir: "tests-ui",
  globalSetup: "./tests-ui/prechauffage.ts",
  fullyParallel: true,
  reporter: [["list"]],
  use: { baseURL: "http://localhost:1421", locale: "fr-FR" },
  // Toujours muet : aucun son pendant les tests.
  projects: [{ name: "chromium", use: { browserName: "chromium", launchOptions: { args: ["--mute-audio"] } } }],
  webServer: {
    command: "npm run essai",
    url: "http://localhost:1421",
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
});
