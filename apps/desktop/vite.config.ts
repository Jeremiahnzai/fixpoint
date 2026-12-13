import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Tauri expects a fixed dev port and must not clear its own console output.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    // WebView2 (Windows) and WebKitGTK 2.40+ both support ES2022.
    target: "es2022",
    sourcemap: false,
    // Each feature route is a separate chunk via React.lazy (see src/app/routes.ts).
    // The 250 KB gzip budget for the initial bundle is enforced by scripts/check-bundle.mjs.
  },
  test: {
    environment: "happy-dom",
    // Timing tests (*.perf.test.*) run by themselves after the rest of the suite: sharing the
    // CPU with 30 other test files made a 26 ms refresh measure 170 ms on an 8-thread laptop.
    projects: [
      {
        extends: true,
        test: {
          name: "unit",
          include: ["src/**/*.test.{ts,tsx}"],
          exclude: ["src/**/*.perf.test.{ts,tsx}"],
          sequence: { groupOrder: 0 },
        },
      },
      {
        extends: true,
        test: {
          name: "perf",
          include: ["src/**/*.perf.test.{ts,tsx}"],
          fileParallelism: false,
          sequence: { groupOrder: 1 },
        },
      },
    ],
  },
});
