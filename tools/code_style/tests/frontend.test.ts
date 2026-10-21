import { describe, expect, test } from "bun:test";
import { format_frontend } from "../src/frontend";

describe("frontend syntax gap formatting", () => {

  test("keeps comments inside empty catch blocks", async () => {

    const source =
      "function read() { try { return localStorage.getItem('key'); } catch {\n\n // storage can fail.\n\n } }";
    const output = await format_frontend(source, "__read.ts");
    expect(output).toContain("// storage can fail.");
    expect(await format_frontend(output, "__read.ts")).toBe(output);

  });

  test("preserves numeric literal spelling", async () => {

    const source =
      "export function key_code() { return ({ Backquote: 0xC0, Space: 0x20 } as Record<string, number>).Backquote; }";
    const output = await format_frontend(source, "__key_code.ts");
    expect(output).toContain("0xC0");
    expect(output).toContain("0x20");
    expect(await format_frontend(output, "__key_code.ts")).toBe(output);

  });
  test("pads functions and callbacks but preserves compact early returns", async () => {

    const source =
      'export function __panel(ok: boolean) { if (!ok) { return null; } const f = () => { const n = 2; return n; }; return f(); }\n';
    const output = await format_frontend(source);
    expect(output).toContain('boolean) {\n\n  if (!ok) {\n    return null;\n  }');
    expect(output).toContain('const f = () => {\n\n');
    expect(await format_frontend(output)).toBe(output);

  });

  test("preserves strings, templates, regexes, comments and side-effect import order", async () => {

    const source =
      'import "./first";\nimport "./second";\n// exact comment\nconst text = `é😀 {\n  keep this\n}`;\nconst raw = /a{2}\\/\\/b/;\nfunction __read() { return \'odd " quote\'; }\n';
    const output = await format_frontend(source, "owner.ts");
    expect(output).toContain('`é😀 {\n  keep this\n}`');
    expect(output).toContain("'odd \" quote'");
    expect(output).toContain('/a{2}\\/\\/b/');
    expect(output.indexOf('"./first"')).toBeLessThan(output.indexOf('"./second"'));
    expect(output).toContain('// exact comment');
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("pads multiline constant objects and arrays", async () => {

    const source =
      'const __styles = {\n  __dock: "a",\n  __page: "b"\n} as const;\nconst __values = [\n  "first long enough value",\n  "second long enough value",\n  "third long enough value",\n  "fourth long enough value"\n];\n';
    const output = await format_frontend(source, "owner.ts");
    expect(output).toContain('const __styles = {\n\n');
    expect(output).toContain('  __page: "b"\n\n} as const;');
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("accepts whitespace-only empty literals", async () => {

    const source = 'const __empty = { notes: [\n\n] };\nconst __options = {\n\n};\n';
    const output = await format_frontend(source, "owner.ts");
    expect(output).toContain("notes: []");
    expect(output).toContain("const __options = {};");
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("stabilizes long return type signatures", async () => {

    const source =
      "function runtime_state(updated_at_ms = 1): universal_state & { esp_players: number; exact_players: number; updated_at_ms: number; world_snapshot: { age_ms: number; generation: number; player_count: number; sampled_at_ms: number } } { return { updated_at_ms } as any; }\n";
    const output = await format_frontend(source, "owner.ts");
    expect(output).toContain("function runtime_state(updated_at_ms = 1): universal_state & {");
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("keeps return padding and literal JSX text", async () => {

    const source =
      'export function __panel() {\n return (\n <section><span>keep  two spaces &amp; é😀</span><button title="unchanged" onClick={() => { const a = 1; console.log(a); }}>press</button></section>\n );\n}\n';
    const output = await format_frontend(source);
    expect(output).toContain('return (\n\n');
    expect(output).toContain('keep  two spaces &amp; é😀');
    expect(await format_frontend(output)).toBe(output);

  });

  test("accepts JSX space spelling changes when emitted text is equal", async () => {

    const source =
      'export function __label(value: string) { return <p>{value}{" "}<span>players</span> {value}{" "}<span>elapsed</span></p>; }\n';
    const output = await format_frontend(source);
    expect(output).toContain("players</span>");
    expect(await format_frontend(output)).toBe(output);

  });

  test("aligns adjacent declarations without reordering evaluation", async () => {

    const output = await format_frontend('const __a = read();\nconst __long = next();\n', "owner.ts");
    expect(output).toContain('const __a    = read();\nconst __long = next();');
    expect(await format_frontend(output, "owner.ts")).toBe(output);

    const multiline = await format_frontend(
      'const __server_active = page === "universal_server" && mode !== "template" && connection === "attached" && Boolean(generation);\nconst __server_poll_ms = mode === "app" ? 2_000 : 10_000;\n',
      "owner.ts"
    );
    expect(multiline).toContain('const __server_active  =');
    expect(multiline).toContain('const __server_poll_ms =');
    expect(await format_frontend(multiline, "owner.ts")).toBe(multiline);

  });

  test("aligns JSX props beside long attribute values", async () => {

    const source  = `export function __panel() { return <button className="${"x".repeat(140)}" disabled={false} title="ok" />; }\n`;
    const output  = await format_frontend(source);
    const columns = output
      .split("\n")
      .filter((line) => /(?:className|disabled|title)\s*=/.test(line))
      .map((line) => line.indexOf("="));
    expect(columns).toHaveLength(3);
    expect(new Set(columns).size).toBe(1);
    expect(await format_frontend(output)).toBe(output);

  });

  test("keeps attached export comments with separate declarations", async () => {

    const output = await format_frontend(
      '/**begin first */\nexport function __first() { return 1; }\n/**begin second */\nexport function __second() { return 2; }\n',
      "owner.ts"
    );
    expect(output).toContain('\n\n/**begin second */\nexport function __second');
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("accepts equivalent emitted objects after line wrapping", async () => {

    const source =
      'export function __notice() { const __motion = (index: number) => ({ index, last: 3, reduced: false }); return <aside data-index={__motion(0).index} />; }\n';
    const output = await format_frontend(source);
    expect(output).toContain('const __motion = (index: number) => ({');
    expect(await format_frontend(output)).toBe(output);

  });

  test("accepts formatting-only parentheses around an indexed type query", async () => {

    const source =
      'const __options = ["a", "b"] as const;\nexport function __pick(value: unknown) { return ["a"].includes(value as typeof __options[number]); }\n';
    const output = await format_frontend(source, "owner.ts");
    expect(output).toContain('(typeof __options)[number]');
    expect(await format_frontend(output, "owner.ts")).toBe(output);

  });

  test("formats declaration files without requesting JavaScript output", async () => {

    const source = '/// <reference types="vite/client" />\n\n\ndeclare module "example/module";\n';
    const output = await format_frontend(source, "vite_env.d.ts");
    expect(output).toContain('/// <reference types="vite/client" />');
    expect(output).toContain('declare module "example/module";');
    expect(await format_frontend(output, "vite_env.d.ts")).toBe(output);

  });

  test("rejects malformed TypeScript", async () => {

    await expect(format_frontend('const broken = ;', "owner.ts")).rejects.toThrow();

  });

});
