import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  base: "./",
  build: {
    assetsInlineLimit: 0,
  },
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  test: {
    environment: "jsdom",
    exclude: [
      ".codex-temp/**",
      "archive/**",
      "v2_ui_beta/**",
      "**/node_modules/**",
      "**/dist/**",
    ],
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["./src/test/__test_setup.ts"],
  },
});
