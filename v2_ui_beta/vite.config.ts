import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({

  base: "./",
  build: {

    assetsInlineLimit: 0,

  },
  clearScreen: false,
  plugins: [react(), tailwindcss()],
  server: {

    fs: {

      allow: [".."],

    },
    port: 1422,
    strictPort: true,

  },

});
