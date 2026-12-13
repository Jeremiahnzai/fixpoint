import { defineConfig, devices } from "@playwright/test";

// Smoke and accessibility tests against the real UI with a mocked backend (src/e2e). CI
// installs Playwright's Chromium. A local run on Windows uses the installed Microsoft Edge
// instead, so no browser has to be downloaded. PW_CHANNEL overrides it: a channel name such as
// `chrome`, or empty for Playwright's own Chromium (`pnpm exec playwright install chromium`).
const PORT = 1430;
const channel =
  process.env.PW_CHANNEL !== undefined
    ? process.env.PW_CHANNEL || undefined
    : !process.env.CI && process.platform === "win32"
      ? "msedge"
      : undefined;

export default defineConfig({
  testDir: "e2e",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  use: { baseURL: `http://localhost:${PORT}`, trace: "retain-on-failure" },
  webServer: {
    command: `pnpm exec vite --mode e2e --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"], channel, viewport: { width: 1280, height: 820 } } }],
});
