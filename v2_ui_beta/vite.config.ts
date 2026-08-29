import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig } from "vitest/config";
import type { Plugin } from "vite";

function latest_scene() {

  const __local = process.env.LOCALAPPDATA;

  if (!__local) return null;
  try {
    const __scene = readFileSync(join(__local, "A7OMIC", "esp_preview_scene.json"));
    const __json  = JSON.parse(__scene.toString("utf8")) as { avatars?: unknown[] };

    return __json.avatars?.length ? __scene : null;
  } catch {
    return null;
  }

}

function avatar_preview_plugin(): Plugin {

  return {

    configureServer(server) {

      server.middlewares.use("/__esp-preview/scene.json", (_request, response) => {

        const __scene = latest_scene();

        response.setHeader("cache-control", "no-store");
        response.setHeader("content-type", "application/json");
        response.statusCode = __scene ? 200 : 404;
        response.end(__scene ?? JSON.stringify({ error: "exact scene cache is empty" }));

      });

    },
    generateBundle(_options, bundle) {

      if (process.env.A7OMIC_HOSTED_PREVIEW !== "1") return;
      const __scene = latest_scene();
      const __background = Object.keys(bundle).find((name) => name.includes("__web_background"));

      if (!__scene) throw new Error("hosted ESP preview needs one cached exact scene");
      if (__background) {
        const __file = __background.split("/").at(-1);

        for (const __entry of Object.values(bundle)) {
          if (__entry.type !== "asset" || typeof __entry.source !== "string" || !__entry.fileName.endsWith(".css")) continue;
          __entry.source = __entry.source.replaceAll(`url(./${__file})`, "none");
        }
        delete bundle[__background];
      }
      this.emitFile({

        fileName: "__esp-preview/scene.json",
        source: __scene,
        type: "asset",

      });

    },
    name: "a7omic-local-avatar-preview",

  };

}

export default defineConfig({

  base: "./",
  build: {

    assetsInlineLimit: 0,

  },
  clearScreen: false,
  plugins: [react(), tailwindcss(), avatar_preview_plugin()],
  publicDir: "src/assets/icons",
  server: {

    fs: {

      allow: ["."],

    },
    port: 1111,
    proxy: {

      "/api": "http://127.0.0.1:1112",
      "/logs": "http://127.0.0.1:1112",

    },
    strictPort: true,

  },
  test: {

    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["./src/__test_setup.ts"],

  },

});
