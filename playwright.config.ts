import { defineConfig } from "@playwright/test";

const PORT = 1430;

export default defineConfig({
  testDir: "screenshots",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  snapshotPathTemplate: "docs/screenshots/{arg}-{projectName}{ext}",
  expect: {
    toHaveScreenshot: {
      threshold: 0.3,
      maxDiffPixels: 12,
      stylePath: "screenshots/screenshot.css",
    },
  },
  use: {
    baseURL: `http://localhost:${PORT}`,
    browserName: "chromium",
    viewport: { width: 1200, height: 780 },
    deviceScaleFactor: 1,
    locale: "en-US",
    timezoneId: "America/Chicago",
  },
  projects: [
    { name: "light", use: { colorScheme: "light" } },
    { name: "dark", use: { colorScheme: "dark" } },
  ],
  webServer: {
    command: `npx vite --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}/preview.html`,
    reuseExistingServer: !process.env.CI,
  },
});
