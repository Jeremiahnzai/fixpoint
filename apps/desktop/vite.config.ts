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
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
