import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, parse } from "node:path";
import { defineConfig } from "vitest/config";
import type { Plugin } from "vite";

function latest_avatar() {

  const __local = process.env.LOCALAPPDATA;

  if (!__local) return null;
  const __root = join(__local, "Fatomic", "avatar_cache");
  try {
    const __files = readdirSync(__root)
      .filter((name) => /^\d+\.image$/.test(name))
      .map((name) => ({ name, modified: statSync(join(__root, name)).mtimeMs }))
      .sort((left, right) => right.modified - left.modified);
    const __latest = __files[0];

    if (!__latest) return null;
    const __bytes = readFileSync(join(__root, __latest.name));
    const __mime  = __bytes[0] === 0x89 && __bytes[1] === 0x50
      ? "image/png"
      : __bytes[0] === 0xff && __bytes[1] === 0xd8
        ? "image/jpeg"
        : __bytes.subarray(8, 12).toString("ascii") === "WEBP"
          ? "image/webp"
          : null;

    if (!__mime) return null;
    return {

      data_url: `data:${__mime};base64,${__bytes.toString("base64")}`,
      user_id: Number(parse(__latest.name).name),

    };
  } catch {
    return null;
  }

}

function latest_scene() {

  const __local = process.env.LOCALAPPDATA;

  if (!__local) return null;
  try {
    const __scene = readFileSync(join(__local, "Fatomic", "esp_preview_scene.json"));
    const __json  = JSON.parse(__scene.toString("utf8")) as { avatars?: unknown[] };

    return __json.avatars?.length ? __scene : null;
  } catch {
    return null;
  }

}

function avatar_preview_plugin(): Plugin {

  return {

    configureServer(server) {

      server.middlewares.use("/__esp-preview/avatar.json", (_request, response) => {

        const __avatar = latest_avatar();

        response.setHeader("cache-control", "no-store");
        response.setHeader("content-type", "application/json");
        response.statusCode = __avatar ? 200 : 404;
        response.end(JSON.stringify(__avatar ?? { error: "avatar cache is empty" }));

      });
      server.middlewares.use("/__esp-preview/scene.json", (_request, response) => {

        const __scene = latest_scene();

        response.setHeader("cache-control", "no-store");
        response.setHeader("content-type", "application/json");
        response.statusCode = __scene ? 200 : 404;
        response.end(__scene ?? JSON.stringify({ error: "exact scene cache is empty" }));

      });

    },
    generateBundle(_options, bundle) {

      if (process.env.FATOMIC_HOSTED_PREVIEW !== "1") return;
      const __avatar = latest_avatar();
      const __scene = latest_scene();
      const __background = Object.keys(bundle).find((name) => name.includes("__web_background"));

      if (!__avatar) throw new Error("hosted ESP preview needs one cached avatar");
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

        fileName: "__esp-preview/avatar.json",
        source: JSON.stringify(__avatar),
        type: "asset",

      });
      this.emitFile({

        fileName: "__esp-preview/scene.json",
        source: __scene,
        type: "asset",

      });

    },
    name: "fatomic-esp-avatar-preview",

  };

}

export default defineConfig({

  base: "./",
  build: {

    assetsInlineLimit: 0,

  },
  clearScreen: false,
  plugins: [react(), tailwindcss(), avatar_preview_plugin()],
  publicDir: "../src/assets/icons",
  server: {

    fs: {

      allow: [".."],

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
