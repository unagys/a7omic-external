import { describe, expect, test } from "bun:test";
import { format_rust } from "../src/rust";

describe("Rust syntax gap formatting", () => {

  test("retains semantic categories in large array and struct literals", () => {

    const source = `struct State {
    status: bool,
    revision: u64,

    player: usize,
    character: usize,
}
fn grouped() {
    let values = HashMap::from([
        (model + offsets::data_model::game_id(), universe_id),
        (model + offsets::data_model::place_id(), place_id),

        (players + offsets::instance::parent(), model),
        (workspace + offsets::instance::parent(), model),
    ]);
    let config = Config {
        model_address: model, universe_identity: universe_id, place_identity: place_id,

        player_service_address: players, workspace_service_address: workspace,
    };
}`;
    const output = format_rust(source);
    expect(output).toContain("place_id),\n\n        (players");
    expect(output).toContain("place_identity: place_id,\n\n        player_service_address");
    expect(output).toContain("revision: u64,\n\n    player: usize");
    expect(output).not.toContain("game_id(), universe_id),\n\n");
    expect(format_rust(output)).toBe(output);

  });

  test("retains literal category comments and normalizes extra group spacing", () => {

    const source = `fn grouped() {
    let values = [
        resolve_model_identity(first_long_argument, second_long_argument),


        // player owners
        resolve_player_owner(third_long_argument, fourth_long_argument),
    ];
}`;
    const output = format_rust(source);
    expect(output).toContain("second_long_argument),\n\n        // player owners\n");
    expect(output).not.toContain("\n\n\n");
    expect(format_rust(output)).toBe(output);

  });

  test("reports compacted category literals instead of deleting their grouping", () => {

    expect(() => format_rust("fn grouped() { let values = [1,\n\n2]; }")).toThrow("grouped Rust literal collapsed");

  });

  test("pads named functions while keeping trivial nested blocks compact", () => {

    const output = format_rust(
      "fn a(x: bool) -> i32 { if x { return 1; } let f = || { let y = 2; y }; f() }\nfn empty() {}\n"
    );
    expect(output).toContain("{\n\n    if x {\n        return 1;\n    }");
    expect(output).toContain("    f()\n\n}");
    expect(output).toContain("fn empty() {}");
    expect(format_rust(output)).toBe(output);

  });

  test("formats borrows of a variable named raw without changing the identifier", () => {

    const source =
      "fn borrowed() { let raw = vec![1, 2]; count(&raw); parse_wrap(&raw, 7); } fn owned() { let mut raw = vec![3]; let checksum = digest(&raw[..offset]); raw[offset..].copy_from_slice(&checksum); fs::write(&path, raw).unwrap(); }";
    const output = format_rust(source);
    expect(output).toContain("count(&raw)");
    expect(output).toContain("parse_wrap(&raw, 7)");
    expect(output).toContain("fs::write(&path, raw)");
    expect(output).not.toContain("&rwx");
    expect(format_rust(output)).toBe(output);

  });

  test("preserves unsafe extern declarations when the parser lacks edition support", () => {

    const source =
      '#[link(name = "kernel32")]\nunsafe extern "system" { fn query_pages(process: *mut u8) -> i32; }\nfn check() { let _ = query_pages as usize; }\n';
    const output = format_rust(source);
    expect(output).toContain('unsafe extern "system"');
    expect(output).not.toContain("__a7omic_unsafe_extern_");
    expect(format_rust(output)).toBe(output);

  });

  test("accepts optional commas in tuple variants and slice patterns", () => {

    const source =
      "enum Action { Select(Option<u8>, Option<u8>,), } fn read(values: &[Option<u8>]) { let [Some(value),] = values else { return }; touch(value); }";
    const output = format_rust(source);
    expect(output).toContain("enum Action");
    expect(output).toContain("let [Some(value)]");
    expect(format_rust(output)).toBe(output);

  });

  test("accepts rustfmt's semicolon after return in an else block", () => {

    const source = "fn ready(flag: bool) -> bool { let value = if flag { true } else { return false }; value }";
    const output = format_rust(source);
    expect(output).toContain("return false");
    expect(format_rust(output)).toBe(output);

  });

  test("retains closure braces that the baseline would remove", () => {

    const output = format_rust("fn a() -> i32 { let f = || { 2 }; f() }");
    expect(output).toContain("|| { 2 }");
    expect(format_rust(output)).toBe(output);

  });

  test("reindents a restored closure after a method chain moves", () => {

    const source = `fn update(&mut self, sampled_at: Instant) {
    while self.samples.len() > 2
        && self.samples.get(1).is_some_and(|sample| {
            sampled_at.saturating_duration_since(sample.sampled_at) >= __fps_min_window
        })
    {
        self.samples.pop_front();
    }
}`;
    const output = format_rust(source);
    const lines  = output.split("\n");
    const opener = lines.findIndex((line) => line.includes(".is_some_and(|sample| {"));
    expect(opener).toBeGreaterThan(-1);

    const indent = (line: string) => /^ */u.exec(line)?.[0].length ?? 0;
    expect(indent(lines[opener])).toBeGreaterThan(8);
    expect(indent(lines[opener + 1])).toBe(indent(lines[opener]) + 4);
    expect(indent(lines[opener + 2])).toBe(indent(lines[opener]));
    expect(format_rust(output)).toBe(output);

  });

  test("pads nested conditions, match arms, loops and unsafe without separating related statements", () => {

    const source = `fn blocks(mut value: i32) -> i32 {
        if value > 0 { value -= 1; value += 2; } else { value = 3; }
        match value { 1 => { value += 1; value += 2; }, _ => { value = 4; } }
        for item in 0..2 { value += item; }
        while value < 8 { value += 1; }
        loop { if value > 8 { break; } value += 1; }
        unsafe { touch(); touch(); }
        value
    }`;
    const output = format_rust(source);
    expect(output).toContain(
      "if value > 0 {\n\n        value -= 1;\n        value += 2;\n\n    } else {\n        value = 3;\n    }"
    );
    expect(output).toContain(
      "match value {\n\n        1 => {\n\n            value += 1;\n            value += 2;\n\n        },"
    );
    expect(output).toContain("for item in 0..2 {\n        value += item;\n    }");
    expect(output).toContain("while value < 8 {\n        value += 1;\n    }");
    expect(output).toContain("loop {\n\n        if value > 8 {\n            break;\n        }");
    expect(output).toContain("unsafe {\n\n        touch();\n        touch();\n\n    }");
    expect(output).not.toContain("\n\n\n");
    expect(format_rust(output)).toBe(output);

  });

  test("keeps block comments attached and normalizes excess boundary padding", () => {

    const source = 'fn read(value: bool) {\n\n\n if value {\n\n\n // keep this reason\n call();\n\n\n }\n\n\n}\n';
    const output = format_rust(source);
    expect(output).toContain('if value {\n        // keep this reason\n        call();\n    }');
    expect(output).not.toContain('\n\n\n');
    expect(format_rust(output)).toBe(output);

  });

  test("retains match arm bodies when the baseline adds or removes braces", () => {

    const source =
      'fn read(value: Option<i32>) -> i32 { match value { Some(x) => { x + 1 }, None => long_call(first_argument(), second_argument(), third_argument(), fourth_argument(), fifth_argument()) } }';
    const output = format_rust(source);
    expect(output).toContain('Some(x) => { x + 1 }');
    expect(output).toContain('None => long_call(');
    expect(format_rust(output)).toBe(output);

  });

  test("restores nested rewritten bodies without overlapping edits", () => {

    const source =
      'fn read() -> i32 { let f = || { match value { Some(x) => { x + 1 }, None => { let g = || { 2 }; g() } } }; f() }';
    const output = format_rust(source);
    expect(output).toContain('Some(x) => { x + 1 }');
    expect(output).toContain('|| { 2 }');
    expect(format_rust(output)).toBe(output);

  });

  test("keeps required match arm commas when removing a baseline-inserted block", () => {

    const source =
      'fn read(x: bool) -> i32 { match x { true => long_call(first_argument(), second_argument(), third_argument(), fourth_argument(), fifth_argument()), false => 0 } }';
    const output = format_rust(source);
    expect(output).toContain('fifth_argument()),');
    expect(format_rust(output)).toBe(output);

  });

  test("keeps tuple constructor pattern meaning with an optional trailing comma", () => {

    const output = format_rust('fn read(x: Option<i32>) -> i32 { match x { Some(value,) => value, None => 0 } }');
    expect(output).toContain('Some(value) => value');
    expect(format_rust(output)).toBe(output);

  });

  test("normalizes tuple pattern commas while retaining one-element tuple destructuring", () => {

    const source =
      'fn pair(pair: (i32, i32)) -> i32 { let (a, b,) = pair; a + b }\nfn single(one: (i32,)) -> i32 { let (a,) = one; a }';
    const output = format_rust(source);
    expect(output).toContain('let (a, b) = pair;');
    expect(output).toContain('let (a,) = one;');
    expect(format_rust(output)).toBe(output);

  });

  test("preserves raw strings, macro trees, attributes and unicode before a function", () => {

    const source = '// é😀\n#[cfg(test)]\nfn a() { let s = r#"{\n  untouched\n}"#; custom!( s , { keep  these } ); }\n';
    const output = format_rust(source);
    expect(output).toContain('r#"{\n  untouched\n}"#');
    expect(output).toContain("custom!( s , { keep  these } )");
    expect(output).toContain("#[cfg(test)]\nfn a()");
    expect(format_rust(output)).toBe(output);

  });

  test("rejects malformed Rust", () => {

    expect(() => format_rust("fn broken() { let x = ;")).toThrow();

  });

  test("reports source-coordinate macros instead of silently changing their values", () => {

    expect(() => format_rust("fn a() -> u32 { line!() }")).toThrow("source-coordinate");
    expect(() => format_rust("fn a() -> u32 { std::column!() }")).toThrow("source-coordinate");

  });

  test("retains tuple meaning when normalizing optional trailing commas", () => {

    const source = 'fn one() -> (i32,) { (1,) }\nfn pair() -> (i32, i32) { (1, 2) }\n';
    const output = format_rust(source);
    expect(output).toContain('(1,)');
    expect(output).toContain('\n\nfn pair()');
    expect(format_rust(output)).toBe(output);

  });

  test("preserves grouped imports and destructuring while rustfmt adjusts optional commas", () => {

    const source =
      'use items::{First, Second,};\nfn read(value: Pair) -> i32 { let Pair { first, second, } = value; first + second }\n';
    const output = format_rust(source);
    expect(output).toContain('use items::{First, Second};');
    expect(output).toContain('let Pair { first, second } = value;');
    expect(format_rust(output)).toBe(output);

  });

  test("separates trait signatures and definitions without detaching their attributes", () => {

    const source = 'trait Values { fn one(&self); #[cfg(test)] fn two(&self); fn three(&self) -> i32 { 3 } }';
    const output = format_rust(source);
    expect(output).toContain('fn one(&self);\n\n    #[cfg(test)]\n    fn two(&self);\n\n    fn three');
    expect(format_rust(output)).toBe(output);

  });

  test("preserves macros, include scope and attached method attributes", () => {

    const source =
      'macro_rules! exact { ($x:expr) => { fn made() { $x } }; }\n#[path = "some/owner.rs"] mod owner;\ninclude!("fragment.rs");\ntrait Thing { fn absent(); #[cfg(test)] fn body(&self) -> Pair { unsafe { call(); } Pair { left: 1, right: 2 } } }\n';
    const output = format_rust(source);
    expect(output).toContain('macro_rules! exact { ($x:expr) => { fn made() { $x } }; }');
    expect(output).toContain('#[path = "some/owner.rs"]\nmod owner;');
    expect(output).toContain('include!("fragment.rs")');
    expect(output).toContain("fn absent();");
    expect(output).toContain("#[cfg(test)]\n    fn body(&self) -> Pair {\n\n");
    expect(format_rust(output)).toBe(output);

  });

  test("keeps the supplied Win32 call compact on both passes", () => {

    const source =
      'fn refresh(hwnd: HWND) -> Result<(), String> { let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER; unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, flags) }.map_err(|error| format!("Windows could not refresh the notification frame: {error}"))?; Ok(()) }';
    const output = format_rust(source);
    expect(output).toContain("unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, flags) }");
    expect(format_rust(output)).toBe(output);

  });

});
