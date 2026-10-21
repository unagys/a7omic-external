import { afterEach, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, rmdir, symlink, unlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { format_files } from "../src/cli";

const created: string[] = [];
async function owner(source: string): Promise<string> {

  const path = fileURLToPath(new URL(`./cli_case_${crypto.randomUUID()}.ts`, import.meta.url));
  await writeFile(path, source);
  created.push(path);
  return path;

}
afterEach(async () => {

  for (const path of created.splice(0)) await unlink(path);

});

describe("explicit owner CLI", () => {

  test.skipIf(process.platform !== "win32")("accepts case-variant absolute paths without hanging", async () => {

    const path    = await owner('const __x = 1;\n');
    const root    = fileURLToPath(new URL("../../../", import.meta.url));
    const variant = root.toLowerCase() + path.slice(root.length);
    const cli     = fileURLToPath(new URL("../src/cli.ts", import.meta.url));
    const result  = spawnSync(process.execPath, [cli, "--check", variant], { timeout: 3000, encoding: "utf8" });

    expect(result.error).toBeUndefined();
    expect(result.status).toBe(0);
    expect(result.stdout).toContain("checked tools/code_style/tests/cli_case_");

  });

  test("check mode compares bytes without writing", async () => {

    const path  = await owner('const __x=1;\r\n');
    const bytes = await readFile(path);
    expect((await format_files([path]))[0].changed).toBe(true);
    expect(await readFile(path)).toEqual(bytes);

  });

  test("keeps consistent CRLF on clean and rewritten owners", async () => {

    const clean   = await owner('const __x = 1;\r\n');
    const changed = await owner('const __y=2;\r\n');

    expect((await format_files([clean]))[0].changed).toBe(false);
    expect((await format_files([changed], true))[0].changed).toBe(true);
    expect(await readFile(changed, "utf8")).toBe('const __y = 2;\r\n');
    expect((await format_files([changed]))[0].changed).toBe(false);

  });

  test("write mode uses the same pipeline and becomes a clean check", async () => {

    const path = await owner('function read() { return 1; }\n');
    expect((await format_files([path], true))[0].changed).toBe(true);
    expect((await format_files([path]))[0].changed).toBe(false);

  });

  test.skipIf(process.platform !== "win32")("rejects a junction ancestor without writing through it", async () => {

    const directory = await mkdtemp(join(tmpdir(), "a7omic-style-junction-"));
    const junction  = fileURLToPath(new URL(`./cli_junction_${crypto.randomUUID()}`, import.meta.url));
    const original  = join(directory, "__owner.ts");
    const bytes     = Buffer.from('const __x=1;\n');
    let linked      = false;

    try {
      await writeFile(original, bytes);
      await symlink(directory, junction, "junction");
      linked = true;
      await expect(format_files([join(junction, "__owner.ts")], true)).rejects.toThrow('symlink or junction');
      expect(await readFile(original)).toEqual(bytes);
    } finally {
      if (linked) await unlink(junction);
      await unlink(original);
      await rmdir(directory);
    }

  });

  test("invalid later input leaves all owners untouched", async () => {

    const paths           = [await owner('const __a=1;'), await owner('const __b=2;')].sort();
    const [first, second] = paths;
    await writeFile(second, 'const broken = ;');
    const bytes = await readFile(first);
    await expect(format_files(paths, true)).rejects.toThrow(second.split(/[\\/]/u).at(-1)!);
    expect(await readFile(first)).toEqual(bytes);
    expect(await readFile(second, "utf8")).toBe('const broken = ;');

  });

  test("CLI errors identify the failing owner and leave it untouched", async () => {

    const path   = await owner('const broken = ;');
    const bytes  = await readFile(path);
    const cli    = fileURLToPath(new URL("../src/cli.ts", import.meta.url));
    const result = spawnSync(process.execPath, [cli, "--write", path], { timeout: 3000, encoding: "utf8" });

    expect(result.error).toBeUndefined();
    expect(result.status).toBe(2);
    expect(result.stderr).toContain(`code style failed: tools/code_style/tests/${path.split(/[\\/]/u).at(-1)}:`);
    expect(await readFile(path)).toEqual(bytes);

  });

  test("rejects archives, vendor, build output, traversal and unsupported files", async () => {

    for (const path of [
      '../outside.rs',
      'archive/ui_v1/owner.ts',
      'apps/desktop/target/owner.rs',
      'crates/example/vendor/src/owner.rs',
      'apps/frontend/src/styles.css',
      'work/owner.ts'
    ]) {
      await expect(format_files([path])).rejects.toThrow('first-party');
    }

  });

  test("accepts the desktop build script owners", async () => {

    const paths   = ["apps/desktop/build.rs", "apps/desktop/build/support.rs"];
    const results = await format_files(paths);
    expect(results).toHaveLength(2);

  });

  test("accepts game target test owners without allowing Cargo target output", async () => {

    const path = "apps/desktop/tests/unit/games/universal/engine/target/test_support.rs";
    await expect(format_files([path])).resolves.toHaveLength(1);
    // a missing source file must reach filesystem validation instead of the output filter.
    const missing = `apps/desktop/tests/unit/games/bladeball/target/cli_missing_${crypto.randomUUID()}.rs`;
    await expect(format_files([missing])).rejects.toThrow("ENOENT");
    await expect(format_files(["apps/desktop/target/owner.rs"])).rejects.toThrow("first-party");
    await expect(format_files(["apps/desktop/tests/unit/games/bladeball/target/target/owner.rs"])).rejects.toThrow(
      "first-party"
    );

  });

});
