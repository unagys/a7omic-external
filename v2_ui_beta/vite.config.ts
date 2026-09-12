import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { execFileSync } from "node:child_process";
import { createReadStream, existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { dirname, extname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import type { Plugin } from "vite";

const __frontend_root   = dirname(fileURLToPath(import.meta.url));
const __repo_root       = dirname(__frontend_root);
const __dependency_root = realpathSync(join(__frontend_root, "node_modules"));

function vd_models_root() {

  const __configured = process.env.A7OMIC_VD_MODELS_DIR;
  const __local      = join(__repo_root, "outputs", "vd_models");

  if (__configured && existsSync(__configured)) return resolve(__configured);
  if (existsSync(__local)) return __local;
  try {
    const __common_git = execFileSync(
      "git",
      ["rev-parse", "--path-format=absolute", "--git-common-dir"],
      { cwd: __repo_root, encoding: "utf8", windowsHide: true },
    ).trim();
    const __shared = join(dirname(__common_git), "outputs", "vd_models");

    return existsSync(__shared) ? __shared : null;
  } catch {
    return null;
  }

}

function safe_asset(root: string, request_path: string) {

  try {
    const __path     = resolve(root, decodeURIComponent(request_path));
    const __relative = relative(root, __path);

    return __relative.startsWith("..") || isAbsolute(__relative) ? null : __path;
  } catch {
    return null;
  }

}

function send_asset(path: string, response: import("node:http").ServerResponse) {

  try {
    if (!statSync(path).isFile()) throw new Error("not a file");
    const __content_types: Record<string, string> = {

      ".image": "image/png",
      ".json": "application/json; charset=utf-8",
      ".obj": "text/plain; charset=utf-8",
      ".png": "image/png",

    };

    response.setHeader("cache-control", "no-store");
    response.setHeader("content-type", __content_types[extname(path).toLowerCase()] ?? "application/octet-stream");
    createReadStream(path).pipe(response);
  } catch {
    response.statusCode = 404;
    response.end(JSON.stringify({ error: "preview asset unavailable" }));
  }

}

function latest_scene() {

  const __local = process.env.LOCALAPPDATA;

  if (!__local) return null;
  try {
    const __live_path = join(__local, "A7OMIC", "esp_preview_scene.json");
    const __scene     = readFileSync(__live_path);
    const __json      = JSON.parse(__scene.toString("utf8")) as {

      avatars?: Array<{ is_local?: unknown; model_key?: unknown; user_id?: unknown }>;

    };
    const __avatar = __json.avatars?.find((avatar) => avatar.is_local === true);

    if (!__avatar || !Number.isSafeInteger(__avatar.user_id) || Number(__avatar.user_id) <= 0) return null;
    try {
      const __exact_path = join(__local, "A7OMIC", "avatar_models", String(__avatar.user_id), "esp_preview_scene.json");
      const __exact      = readFileSync(__exact_path);
      const __exact_json = JSON.parse(__exact.toString("utf8")) as {

        avatars?: Array<{ is_local?: unknown; model_key?: unknown; user_id?: unknown }>;
        format?: unknown;
        source?: unknown;

      };
      const __exact_avatar = __exact_json.avatars?.length === 1 ? __exact_json.avatars[0] : null;
      const __live_key     = typeof __avatar.model_key === "string" ? __avatar.model_key : "";
      const __exact_key    = typeof __exact_avatar?.model_key === "string" ? __exact_avatar.model_key : "";
      const __legacy_fresh = !__live_key && statSync(__exact_path).mtimeMs >= statSync(__live_path).mtimeMs;

      if (__exact_json.format === 2
        && __exact_json.source === "exact_local_cache"
        && __exact_avatar?.is_local === true
        && __exact_avatar.user_id === __avatar.user_id
        && __exact_key
        && (__legacy_fresh || __exact_key === __live_key)) return __exact;
    } catch {
      // exact cache is optional
    }
    return __scene;
  } catch {
    return null;
  }

}

function avatar_preview_plugin(): Plugin {

  return {

    configureServer(server) {

      server.middlewares.use((request, response, next) => {

        const __url = request.url?.split("?", 1)[0] ?? "";

        if (__url === "/__esp-preview/scene.json") {
          const __scene = latest_scene();

          response.setHeader("cache-control", "no-store");
          response.setHeader("content-type", "application/json");
          response.statusCode = __scene ? 200 : 404;
          response.end(__scene ?? JSON.stringify({ error: "exact scene cache is empty" }));
          return;
        }
        if (__url.startsWith("/__esp-preview/avatar/")) {
          const __user_id = __url.slice("/__esp-preview/avatar/".length).replace(/\.image$/i, "");
          const __root    = process.env.LOCALAPPDATA
            ? join(process.env.LOCALAPPDATA, "A7OMIC", "avatar_cache")
            : null;

          if (!__root || !/^\d+$/.test(__user_id)) {
            response.statusCode = 404;
            response.end();
            return;
          }
          const __path = safe_asset(__root, `${__user_id}.image`);

          if (__path) send_asset(__path, response);
          else {
            response.statusCode = 404;
            response.end();
          }
          return;
        }
        if (__url.startsWith("/__vd-models/")) {
          const __root = vd_models_root();
          const __path = __root ? safe_asset(__root, __url.slice("/__vd-models/".length)) : null;

          if (__path) send_asset(__path, response);
          else {
            response.statusCode = 404;
            response.end(JSON.stringify({ error: "VD model pack unavailable" }));
          }
          return;
        }
        next();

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

      allow: [__frontend_root, __dependency_root],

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
  worker: {

    format: "es",

  },

});
