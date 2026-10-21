import { afterEach, describe, expect, it, vi } from "vitest";

import { create_lua_context, get_lua_completions } from "../../../../src/landing/scripting/__completion";

function discovery_counter() {

  const original = String.prototype.matchAll;
  let locals     = 0;
  let members    = 0;
  vi.spyOn(String.prototype, "matchAll").mockImplementation(function (this: string, expression) {

    const pattern = expression instanceof RegExp ? expression.source : "";
    if (pattern === "\\blocal\\s+(?:function\\s+)?([A-Za-z_]\\w*)") locals += 1;
    if (pattern.startsWith("\\b") && pattern.endsWith("[.:]([A-Za-z_]\\w*)")) members += 1;
    return original.call(this, expression);

  });
  return { locals: () => locals, members: () => members };

}

afterEach(() => {

  vi.restoreAllMocks();

});

describe("completion candidate reuse", () => {

  it("reuses discovery across automatic and forced requests at the same caret", () => {

    const source        = "local variable_one = 1\nva";
    const context       = create_lua_context();
    const expect_auto   = get_lua_completions(source, source.length)!;
    const expect_forced = get_lua_completions(source, source.length, [], true)!;
    const count         = discovery_counter();
    for (const forced of [false, true, false, true]) {
      expect(get_lua_completions(source, source.length, [], forced, context)).toEqual(
        forced ? expect_forced : expect_auto
      );
    }
    expect(count.locals()).toBe(1);

  });

  it("keeps eighty results after excluding the exact automatic word", () => {

    const globals = ["runtime_", ...Array.from({ length: 120 }, (_, index) => `runtime_${index}`)];
    const context = create_lua_context();
    for (const forced of [true, false, true, false]) {
      const result = get_lua_completions("runtime_", 8, globals, forced, context)!;
      expect(result).toEqual(get_lua_completions("runtime_", 8, globals, forced));
      expect(result.suggestions).toHaveLength(80);
      expect(result.suggestions.some((item) => item.label === "runtime_")).toBe(forced);
    }

  });

  it("does not let returned arrays or suggestion objects corrupt the cached entry", () => {

    const context  = create_lua_context();
    const expected = get_lua_completions("pr", 2)!;
    const first    = get_lua_completions("pr", 2, [], false, context)!;
    first.from = 99;
    first.suggestions[0]!.label = "corrupt";
    first.suggestions[0]!.insert = "corrupt";
    first.suggestions[0]!.detail = "corrupt";
    first.suggestions.splice(1);
    expect(get_lua_completions("pr", 2, [], false, context)).toEqual(expected);

  });

  it("recognizes current globals even when their original array was mutated", () => {

    const context = create_lua_context();
    const globals = ["runtime_old"];
    expect(get_lua_completions("runtime_", 8, globals, true, context)?.suggestions[0]?.label).toBe("runtime_old");
    globals[0] = "runtime_new";
    const result = get_lua_completions("runtime_", 8, globals, true, context);
    expect(result).toEqual(get_lua_completions("runtime_", 8, globals, true));
    expect(result?.suggestions[0]?.label).toBe("runtime_new");
    globals.push("runtime_second");
    expect(get_lua_completions("runtime_", 8, globals, true, context)).toEqual(
      get_lua_completions("runtime_", 8, globals, true)
    );

  });

  it("reuses equal new global arrays and recalculates changed order", () => {

    const context = create_lua_context();
    const count   = discovery_counter();
    get_lua_completions("ru", 2, ["runtime_a", "runtime_b"], true, context);
    get_lua_completions("ru", 2, ["runtime_a", "runtime_b"], false, context);
    expect(count.locals()).toBe(1);
    get_lua_completions("ru", 2, ["runtime_b", "runtime_a"], false, context);
    expect(count.locals()).toBe(2);

  });

  it("invalidates after a same-source edit event and explicit clear", () => {

    const context = create_lua_context();
    const source  = "local variable = 1\nva";
    const count   = discovery_counter();
    get_lua_completions(source, source.length, [], true, context);
    get_lua_completions(source, source.length, [], true, context);
    expect(count.locals()).toBe(1);
    context.edit(source, source, [{ rangeOffset: source.length, rangeLength: 0, text: "" }]);
    get_lua_completions(source, source.length, [], true, context);
    expect(count.locals()).toBe(2);
    context.clear();
    get_lua_completions(source, source.length, [], true, context);
    expect(count.locals()).toBe(3);

  });

  it("replaces its last entry when the source or caret changes", () => {

    const context = create_lua_context();
    const requests = [

      ["local first = 1\npr", 18],
      ["local first = 1\npr", 17],
      ["local second = 1\npr", 19],
      ["local first = 1\npr", 18]

    ] as const;
    const expected = requests.map(([source, caret]) => get_lua_completions(source, caret, [], true));
    const count    = discovery_counter();
    for (const [index, [source, caret]] of requests.entries()) {
      expect(get_lua_completions(source, caret, [], true, context)).toEqual(expected[index]);
    }
    expect(count.locals()).toBe(4);

  });

  it("keeps members, inferred service aliases and exact-caret exclusion fresh", () => {

    const source   = 'local players = game:GetService("Players")\nplayers:CustomMember()\nplayers:GetP';
    const expected = get_lua_completions(source, source.length, ["players.RuntimeMember"], true);
    const context  = create_lua_context();
    const count    = discovery_counter();
    for (const forced of [true, false, true]) {
      expect(get_lua_completions(source, source.length, ["players.RuntimeMember"], forced, context)).toEqual(expected);
    }
    expect(count.members()).toBe(1);

  });

  it("preserves every caret and forced mode across comments, strings and declarations", () => {

    const snippets = [

      "local function track(root_part, char)\nroo",
      "--[[open\npr",
      "--[=[closed]=]\npr",
      'local text = "pri"\npr',
      'local players = game:GetService("Players")\nplayers.LocalPlayer.Character:FindF',
      "runtime_",
      "local local_name = 1\nlo"

    ];
    const globals   = Array.from({ length: 120 }, (_, index) => `runtime_${index}`);
    let comparisons = 0;
    for (const source of snippets) {
      const context = create_lua_context();
      for (let caret = -1; caret <= source.length + 1; caret++)
        for (const forced of [false, true, false, true]) {
          expect(get_lua_completions(source, caret, globals, forced, context)).toEqual(
            get_lua_completions(source, caret, globals, forced)
          );
          comparisons++;
        }
    }
    console.info("completion_candidates_parity_receipt", JSON.stringify({ snippets: snippets.length, comparisons }));

  });

  it("keeps independent context caches and structural context fallback", () => {

    const first  = create_lua_context();
    const second = create_lua_context();
    const count  = discovery_counter();
    get_lua_completions("pr", 2, [], true, first);
    get_lua_completions("pr", 2, [], true, second);
    get_lua_completions("pr", 2, [], false, first);
    expect(count.locals()).toBe(2);
    const structural = { ...create_lua_context() };
    get_lua_completions("pr", 2, [], true, structural);
    get_lua_completions("pr", 2, [], false, structural);
    expect(count.locals()).toBe(4);

  });

  it("caches an empty candidate result without hiding later edits or globals", () => {

    const context = create_lua_context();
    const count   = discovery_counter();
    expect(get_lua_completions("zzzz", 4, [], true, context)).toBeNull();
    expect(get_lua_completions("zzzz", 4, [], false, context)).toBeNull();
    expect(count.locals()).toBe(1);
    expect(get_lua_completions("zzzz", 4, ["zzzz_new"], true, context)?.suggestions[0]?.label).toBe("zzzz_new");
    expect(count.locals()).toBe(2);

  });

});
