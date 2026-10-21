import { afterEach, describe, expect, it, vi } from "vitest";

import { create_lua_context, get_lua_completions } from "../../../../src/landing/scripting/__completion";
import { create_lua_symbols } from "../../../../src/landing/scripting/__completion_symbols";

const __snippets = [

  "local\n",
  "local function\n",
  "local function\r\n",
  "local function\nname",
  "local local\n",
  "local name\n",
  "function\n",
  "function name\n",
  "function name(\n",
  "function(\n",
  "function name(first,\nsecond",
  "function name(first,\nsecond)\n",
  "function function\n",
  "local function name(first,\nsecond)\n",
  "-- local comment\n",
  "[=[local inside\n]=]\n",
  "function name(first,\nfunction nested(\n",
  "alocal ignored\n",
  "local\u2028function\n",
  "function name(foo: string, ..., _bar = 1)\n",
  "local first\nlocal first\n",
  "élocal ascii\n",
  "function name(😀, valid)\n",
  "local function\n-- broken\n"

];

function original_names(source: string, parameters: boolean) {

  const names: string[] = [];
  if (parameters) {
    for (const match of source.matchAll(/\bfunction(?:\s+[A-Za-z_]\w*)?\s*\(([^)]*)\)/g)) {
      for (const value of match[1]!.split(",")) {
        const name = value.trim().match(/^[A-Za-z_]\w*/)?.[0];
        if (name) names.push(name);
      }
    }
  } else {
    for (const match of source.matchAll(/\blocal\s+(?:function\s+)?([A-Za-z_]\w*)/g)) names.push(match[1]!);
  }
  return [...new Set(names)];

}

function compare_names(symbols: ReturnType<typeof create_lua_symbols>, source: string) {

  expect([...new Set(symbols.locals(source))]).toEqual(original_names(source, false));
  expect([...new Set(symbols.parameters(source))]).toEqual(original_names(source, true));

}

afterEach(() => {

  vi.restoreAllMocks();

});

describe("completion symbol prefixes", () => {

  it("retains completed declarations while unfinished multiline matches stay fresh", () => {

    let comparisons = 0;
    for (const snippet of __snippets) {
      const symbols = create_lua_symbols();
      const prefix  = "local preserved = 1\nfunction stable(stable_arg)\nend\n" + snippet;
      for (const suffix of [
        "",
        "x",
        "()",
        "next(first, second)",
        "\n",
        "\nname",
        "\n(first,\nsecond)\n",
        "-- tail\n"
      ]) {
        compare_names(symbols, prefix + suffix);
        comparisons += 2;
      }
    }
    console.info("completion_symbols_boundaries_receipt", JSON.stringify({ comparisons }));

  });

  it("reconsiders the optional function branch after a newline", () => {

    const symbols = create_lua_symbols();
    expect([...symbols.locals("local function\n")]).toEqual(["function"]);
    expect([...symbols.locals("local function\nactual")]).toEqual(["actual"]);
    expect([...symbols.locals("local function\nactual\nlocal other")]).toEqual(["actual", "other"]);

  });

  it("does not publish incomplete parameter headers or lose nested raw matches", () => {

    const symbols = create_lua_symbols();
    for (const source of [
      "function first(\n",
      "function first(\narg",
      "function first(\narg)\n",
      "function first(\narg)\nfunction next(foo,\n",
      "function first(\narg)\nfunction next(foo,\nbar)\n"
    ]) {
      compare_names(symbols, source);
    }

  });

  it("keeps full-source locals and only before-caret parameters", () => {

    const source  = "local early = 1\nzz\nlocal zz_after = 2\nfunction future(zz_parameter)\nend";
    const caret   = source.indexOf("zz") + 2;
    const context = create_lua_context();
    const result  = get_lua_completions(source, caret, [], true, context);
    expect(result).toEqual(get_lua_completions(source, caret, [], true));
    expect(result?.suggestions.map((item) => item.label)).toContain("zz_after");
    expect(result?.suggestions.map((item) => item.label)).not.toContain("zz_parameter");

  });

  it("validates actual prefix contents despite a misleading same-length edit hint", () => {

    const context = create_lua_context();
    const before  = "local old_name = 1\nna";
    get_lua_completions(before, before.length, [], true, context);
    const source = "local new_name = 1\nna";
    context.edit(before, source, [{ rangeOffset: before.length, rangeLength: 0, text: "" }]);
    expect(get_lua_completions(source, source.length, [], true, context)).toEqual(
      get_lua_completions(source, source.length, [], true)
    );
    expect(
      get_lua_completions(source, source.length, [], true, context)?.suggestions.map((item) => item.label)
    ).not.toContain("old_name");

  });

  it("handles arbitrary prefix edits, caret rewinds and missing edit events", () => {

    const context = create_lua_context();
    for (const source of [
      "local original = 1\nfunction track(arg)\npr",
      "local replacement = 1\npr",
      "local\nfunction\nnew_name(arg,\nsecond)\npr",
      "pr",
      "local original = 1\nfunction track(arg)\npr"
    ]) {
      for (const caret of [source.length, 2, source.length - 1, source.length]) {
        expect(get_lua_completions(source, caret, [], true, context)).toEqual(
          get_lua_completions(source, caret, [], true)
        );
      }
    }

  });

  it("keeps independent owners and discards retained names on clear", () => {

    const first  = create_lua_symbols();
    const second = create_lua_symbols();
    compare_names(first, "local first\n");
    compare_names(second, "local second\n");
    first.clear();
    compare_names(first, "local replacement\n");
    compare_names(second, "local second\nlocal extra");

  });

  it("matches raw regex results across deterministic append, replace and delete histories", () => {

    let seed        = 91;
    let comparisons = 0;
    for (let history = 0; history < 48; history++) {
      const symbols = create_lua_symbols();
      let source    = "";
      for (let edit = 0; edit < 80; edit++) {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        const text   = __snippets[seed % __snippets.length]!;
        const offset = seed % (source.length + 1);
        source =
          edit % 4 === 0
            ? source.slice(0, offset) + text
            : edit % 4 === 1
              ? source.slice(0, offset)
              : edit % 4 === 2
                ? text + source
                : source + text;
        compare_names(symbols, source);
        comparisons += 2;
      }
    }
    console.info("completion_symbols_histories_receipt", JSON.stringify({ comparisons }));

  });

  it("preserves public results at every caret across multiline headers and context guards", () => {

    let comparisons = 0;
    for (const source of __snippets.map((value) => "local retained = 1\n" + value + "\npr")) {
      const context = create_lua_context();
      for (let caret = -1; caret <= source.length + 1; caret++) {
        for (const forced of [false, true]) {
          expect(get_lua_completions(source, caret, ["runtime_extra"], forced, context)).toEqual(
            get_lua_completions(source, caret, ["runtime_extra"], forced)
          );
          comparisons++;
        }
      }
    }
    console.info("completion_symbols_public_receipt", JSON.stringify({ comparisons }));

  });

  it("scans only the changed tail after completed prefixes are warm", () => {

    const prefix  = Array.from({ length: 2_048 }, (_, index) => `local variable_${index} = ${index}\n`).join("");
    const symbols = create_lua_symbols();
    compare_names(symbols, prefix + "pr");
    const original = String.prototype.matchAll;
    let units      = 0;
    let calls      = 0;
    vi.spyOn(String.prototype, "matchAll").mockImplementation(function (this: string, pattern) {

      if (pattern instanceof RegExp && pattern.source.startsWith("\\blocal\\s+")) {
        calls++;
        units += String(this).length;
      }
      return original.call(this, pattern);

    });
    for (let edit = 0; edit < 24; edit++) [...symbols.locals(prefix + (edit % 2 === 0 ? "pri" : "pr"))];
    expect({ calls, units }).toEqual({ calls: 24, units: 60 });
    console.info(
      "completion_symbols_work_receipt",
      JSON.stringify({
        prefix_units: prefix.length,
        edits: 24,
        original_receiver_units: 1_273_884,
        cached_receiver_units: units,
        calls,
        scope:
          "warm local regex receiver units; exact-prefix comparison and scoring remain; cold newline probe adds work"
      })
    );

  });

});
