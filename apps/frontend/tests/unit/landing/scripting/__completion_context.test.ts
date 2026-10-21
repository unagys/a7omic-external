import { describe, expect, it } from "vitest";

import { create_lua_context, get_lua_completions } from "../../../../src/landing/scripting/__completion";
import type { source_edit } from "../../../../src/landing/scripting/__source_stats";

function apply_edits(source: string, changes: readonly source_edit[]) {

  for (const change of [...changes].sort((first, second) => second.rangeOffset - first.rangeOffset))
    source = source.slice(0, change.rangeOffset) + change.text + source.slice(change.rangeOffset + change.rangeLength);
  return source;

}

function compare(source: string, context: ReturnType<typeof create_lua_context>) {

  for (const caret of [
    source.length,
    0,
    ...Array.from({ length: source.length + 1 }, (_, index) => index),
    -1,
    source.length + 1
  ]) {
    for (const forced of [false, true]) {
      expect(get_lua_completions(source, caret, ["print_alias", "runtime.member"], forced, context)).toEqual(
        get_lua_completions(source, caret, ["print_alias", "runtime.member"], forced)
      );
    }
  }

}

describe("completion line context", () => {

  it("keeps exact results at every caret across strings, escapes and long delimiters", () => {

    const snippets = [

      "print\npr",
      "-- comment\npr",
      "--[[comment\nmore]]\npr",
      "--[==[comment\n]==] pr",
      'local text = "one\\\ntwo"\npr',
      "local text = 'one\\\r\ntwo'\r\npr",
      "local text = [=[one\ntwo]=]\npr",
      "local text = [==[one\n]=]two]==]\npr",
      "--[=[a\n]=]\n-- tail\npr",
      "--[=\npr",
      "local value = [\npr",
      "\uD800😀\npr",
      "local players = game:GetService(\"Players\")\nplayers:GetP",
      "local function track(root_part, character)\n    roo\nend"

    ];
    for (const source of snippets) compare(source, create_lua_context());
    console.info(
      "completion_context_parity_receipt",
      JSON.stringify({
        snippets: snippets.length,
        caret_mode_comparisons: snippets.reduce((total, source) => total + 2 * (source.length + 5), 0)
      })
    );

  });

  it("reuses a prefix while typing and undoing the active line", () => {

    const context = create_lua_context();
    let source    = "--[=[closed\ncomment]=]\nlocal value = 1\npr";
    get_lua_completions(source, source.length, [], true, context);
    for (const text of ["i", "n", "t", ".", ":", "\n", "--", "\n", "é😀"]) {
      const before  = source;
      const changes = [{ rangeOffset: before.length, rangeLength: 0, text }];

      source += text;
      context.edit(before, source, changes);
      compare(source, context);
      context.edit(source, before, [{ rangeOffset: before.length, rangeLength: text.length, text: "" }]);
      source = before;
      compare(source, context);
    }

  });

  it("invalidates a completed line when an earlier edit changes quote or comment state", () => {

    for (const text of ['"', "--[[", "--[=[", "[==["]) {
      const context = create_lua_context();
      const before  = "local value = 1\nlocal next_value = 2\npr";
      const changes = [{ rangeOffset: 0, rangeLength: 0, text }];
      const source  = apply_edits(before, changes);

      get_lua_completions(before, before.length, [], true, context);
      context.edit(before, source, changes);
      compare(source, context);
    }

  });

  it("handles exact checkpoint edits, deleted newlines and multi-cursor replacements", () => {

    const before = "local a = 1\nlocal b = 2\npr";
    for (const changes of [
      [{ rangeOffset: before.lastIndexOf("\n") + 1, rangeLength: 0, text: '"' }],
      [{ rangeOffset: before.lastIndexOf("\n"), rangeLength: 1, text: "\\" }],
      [
        { rangeOffset: before.length, rangeLength: 0, text: "i" },
        { rangeOffset: 0, rangeLength: 5, text: "--[=[" }
      ]
    ]) {
      const context = create_lua_context();
      const source  = apply_edits(before, changes);

      get_lua_completions(before, before.length, [], true, context);
      context.edit(before, source, changes);
      compare(source, context);
    }

  });

  it("rejects stale, missing and invalid edit hints", () => {

    const before = "-- open\npr";
    const source = "--[[open\npr";
    for (const [old, changes] of [
      [undefined, []],
      ["another", []],
      [before, []],
      [before, [{ rangeOffset: -1, rangeLength: 0, text: "[" }]],
      [before, [{ rangeOffset: 0, rangeLength: 0.5, text: "[" }]],
      [before, [{ rangeOffset: 0, rangeLength: 99, text: "[" }]],
      [
        before,
        [
          { rangeOffset: 0, rangeLength: 2, text: "[" },
          { rangeOffset: 1, rangeLength: 1, text: "[" }
        ]
      ],
      [before, [{ rangeOffset: before.length, rangeLength: 0, text: "" }]]
    ] as Array<[string | undefined, source_edit[]]>) {
      const context = create_lua_context();

      get_lua_completions(before, before.length, [], true, context);
      context.edit(old, source, changes);
      compare(source, context);
    }

  });

  it("uses current globals and preserves forced, fuzzy and eighty-result behavior", () => {

    const context = create_lua_context();
    const source  = "local value = 1\nruntime_";
    for (const globals of [[], ["runtime_new"], Array.from({ length: 120 }, (_, index) => `runtime_${index}`)]) {
      for (const forced of [false, true]) {
        expect(get_lua_completions(source, source.length, globals, forced, context)).toEqual(
          get_lua_completions(source, source.length, globals, forced)
        );
      }
    }
    compare("local value = 1\ngm", context);

  });

  it("recounts external replacements, rewound carets and independent documents", () => {

    const context = create_lua_context();
    for (const source of ["--[[one\ntwo\npr", "local a = 1\npr", "--[=[open\npr", "pr"]) {
      compare(source, context);
      context.clear();
      compare(source, context);
    }
    const second = create_lua_context();
    compare("local b = 2\npr", second);
    compare("--[=[one\ntwo\npr", context);

  });

  it("continues long strings and escaped quotes across completed lines", () => {

    for (const before of ["--[==[text\n", "local a = [=[text\n", 'local a = "escaped\\\n', "-- line\n"]) {
      const context = create_lua_context();
      let source    = before;
      get_lua_completions(source, source.length, [], true, context);
      for (const text of ["]", "=", "]", '"', "\n", "pr"]) {
        const old = source;
        source += text;
        context.edit(old, source, [{ rangeOffset: old.length, rangeLength: 0, text }]);
        expect(get_lua_completions(source, source.length, [], true, context)).toEqual(
          get_lua_completions(source, source.length, [], true)
        );
      }
    }

  });

});
