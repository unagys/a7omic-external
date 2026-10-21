import { lstat, readFile, realpath, writeFile } from "node:fs/promises";
import { dirname, extname, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { format_frontend } from "./frontend";
import { format_rust } from "./rust";

const root      = fileURLToPath(new URL("../../../", import.meta.url));
const forbidden = new Set(["archive", "vendor", "node_modules", "target", "gen", "dist", "build", "work", ".git"]);
const allowed   =
  /^(?:apps\/desktop\/(?:src|tests)\/|apps\/desktop\/examples\/avatar_assets\.rs$|apps\/desktop\/build(?:\.rs$|\/support\.rs$)|bootstrapper\/(?:src|tests)\/|bootstrapper\/build\.rs$|crates\/[^/]+\/(?:src|tests)\/|tools\/a7mc_pack\/(?:src|tests)\/|apps\/frontend\/(?:src|tests)\/|tools\/code_style\/(?:src|tests)\/)/u;

async function target(input: string): Promise<string> {

  const path        = resolve(root, input);
  const name        = relative(root, path).split(sep).join("/");
  const test_target = name.startsWith("apps/desktop/tests/unit/games/universal/engine/target/")
    ? 7
    : name.startsWith("apps/desktop/tests/unit/games/bladeball/target/")
      ? 6
      : -1;
  const build_owner = name === "apps/desktop/build/support.rs";
  if (
    name.startsWith("../") ||
    !allowed.test(name) ||
    name
      .split("/")
      .some(
        (part, index) =>
          forbidden.has(part) &&
          !(index === test_target && part === "target") &&
          !(build_owner && index === 2 && part === "build")
      ) ||
    ![".rs", ".ts", ".tsx"].includes(extname(path))
  )
    throw new Error(`not an explicit first-party source owner: ${input}`);
  let current = path;
  while (relative(root, current) !== "") {
    if ((await lstat(current)).isSymbolicLink()) throw new Error(`symlink or junction source rejected: ${input}`);
    const parent = dirname(current);
    if (parent === current) throw new Error(`source ancestry does not reach the repository: ${input}`);
    current = parent;
  }
  const canonical = await realpath(path);
  if (!(await lstat(path)).isFile() || relative(path, canonical) !== "")
    throw new Error(`source is not a plain local file: ${input}`);
  return canonical;

}

async function edition(path: string): Promise<"2015" | "2018" | "2021" | "2024"> {

  let directory = dirname(path);
  while (directory !== dirname(directory)) {
    try {
      const manifest        = await readFile(resolve(directory, "Cargo.toml"), "utf8");
      const package_section = manifest.match(/^\[package\]\s*\n([\s\S]*?)(?=^\[|$(?![\s\S]))/mu)?.[1];
      const value           = package_section?.match(/^edition\s*=\s*"(2015|2018|2021|2024)"/mu)?.[1];
      if (!value) throw new Error(`missing or inherited edition needs an explicit manifest resolution: ${directory}`);
      return value as "2015" | "2018" | "2021" | "2024";
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    if (directory === resolve(root)) break;
    directory = dirname(directory);
  }
  throw new Error(`no owning Cargo manifest: ${path}`);

}

export async function format_files(inputs: string[], write = false): Promise<{ path: string; changed: boolean }[]> {

  if (!inputs.length) throw new Error("at least one explicit owner is required");
  const paths                                                          = [...new Set(await Promise.all(inputs.map(target)))].toSorted();
  const prepared: { path: string; original: Buffer; output: string }[] = [];
  for (const path of paths) {
    const original = await readFile(path);
    if (!Buffer.from(original.toString("utf8")).equals(original)) throw new Error(`source is not valid UTF-8: ${path}`);
    const source       = original.toString("utf8");
    const crlf         = source.includes("\r\n") && !source.replaceAll("\r\n", "").includes("\n");
    const format_owner =
      extname(path) === ".rs"
        ? (source: string) => edition(path).then((value) => format_rust(source, value))
        : (source: string) => format_frontend(source, path);
    try {
      const formatted = await format_owner(source);
      if ((await format_owner(formatted)) !== formatted) throw new Error("formatter is not idempotent");
      const output = crlf ? formatted.replace(/\r?\n/gu, "\r\n") : formatted;
      prepared.push({ path, original, output });
    } catch (error) {
      const name    = relative(root, path).split(sep).join("/");
      const message = error instanceof Error ? error.message : String(error);
      throw new Error(`${name}: ${message}`, { cause: error });
    }
  }
  // validate the whole selection before writing any owner.
  if (write) {
    for (const item of prepared) {
      if (!(await readFile(item.path)).equals(item.original))
        throw new Error(`owner changed during formatting: ${item.path}`);
    }
    for (const item of prepared) {
      if (!item.original.equals(Buffer.from(item.output))) await writeFile(item.path, item.output, "utf8");
    }
  }
  return prepared.map((item) => ({
    path: relative(root, item.path).split(sep).join("/"),
    changed: !item.original.equals(Buffer.from(item.output))
  }));

}

async function main(): Promise<void> {

  const args  = process.argv.slice(2);
  const write = args.includes("--write");
  if (args.includes("--check") && write) throw new Error("choose --check or --write, not both");
  if (args.some((arg) => arg.startsWith("--") && !["--check", "--write"].includes(arg)))
    throw new Error("unknown option");
  let inputs = args.filter((arg) => !arg.startsWith("--"));
  if (!inputs.length) {
    const selected = JSON.parse(await readFile(new URL("../owners.json", import.meta.url), "utf8"));
    if (!Array.isArray(selected.owners) || selected.owners.some((owner: unknown) => typeof owner !== "string")) {
      throw new Error("invalid reviewed owner selection");
    }
    inputs = selected.owners;
  }
  const results = await format_files(inputs, write);
  for (const result of results)
    console.log(`${result.changed ? (write ? "formatted" : "differs") : "checked"} ${result.path}`);
  if (!write && results.some((result) => result.changed)) process.exitCode = 1;

}

if (import.meta.main) {
  main().catch((error) => {

    console.error(`code style failed: ${error.message}`);
    process.exitCode = 2;

  });
}
