import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const tauri = join(repo, "node_modules", ".bin", "tauri.exe");
const result = spawnSync(tauri, ["build", ...process.argv.slice(2)], {
  cwd: repo,
  env: {
    ...process.env,
    TAURI_APP_PATH: "apps/desktop",
    TAURI_FRONTEND_PATH: ".",
  },
  stdio: "inherit",
});

if (result.error) throw result.error;
process.exit(result.status ?? 1);
