import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { create_source_json } from "../../../../src/landing/scripting/__source_json";
import { open_session, type workspace_file } from "../../../../src/landing/scripting/__workspace_session";
import type { source_edit } from "../../../../src/landing/scripting/__source_stats";

const __padding = "a".repeat(12_000);
const __large   = __padding + '"é😀\\\n\ud800\udc00\ud800' + __padding;
const __key     = "a7omic.luavm.workspace.session.v1";

function exact(cache: ReturnType<typeof create_source_json>, source: string) {

  const value = cache.read(source);

  if (value) {
    expect(value.source).toBe(source);
    expect(value.encoded).toBe(JSON.stringify(source));
    expect(JSON.parse(value.encoded)).toBe(source);
  }
  return value;

}

function apply(source: string, changes: readonly source_edit[]) {

  let next = source;

  for (const change of [...changes].sort((first, second) => second.rangeOffset - first.rangeOffset))
    next = next.slice(0, change.rangeOffset) + change.text + next.slice(change.rangeOffset + change.rangeLength);
  return next;

}

beforeEach(() => window.localStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe("shared source JSON", () => {

  it("keeps cold and small reads on the original serializer, then reuses one current result", () => {

    const cache = create_source_json();

    expect(cache.read(__large)).toBeUndefined();
    cache.edit(__large, __large + "x", [{ rangeOffset: __large.length, rangeLength: 0, text: "x" }]);
    const value = exact(cache, __large + "x");

    expect(value).toBeDefined();
    expect(cache.read(__large + "x")).toBe(value);
    cache.edit(__large + "x", __large + "x", []);
    expect(cache.read(__large + "x")).toBe(value);
    expect(cache.read("small")).toBeUndefined();
    cache.edit("small", "smallx", [{ rangeOffset: 5, rangeLength: 0, text: "x" }]);
    expect(cache.read("smallx")).toBeUndefined();

  });

  it("matches full JSON bytes for escaped characters and Unicode edit neighborhoods", () => {

    const alphabet  = ["a", '"', "\\", "\n", "\u0000", "é", "\ud800", "\udc00"];
    const samples   = ["", ...alphabet, ...alphabet.flatMap((first) => alphabet.map((second) => first + second))];
    let comparisons = 0;

    for (const sample of samples) {
      const before = __padding + sample + __padding;

      for (let from = 0; from <= sample.length; from += 1) {
        for (let to = from; to <= sample.length; to += 1) {
          for (const text of ["", ...alphabet, "😀", "\r\n", "\t\b\f"]) {
            const cache  = create_source_json();
            const change = { rangeOffset: __padding.length + from, rangeLength: to - from, text };
            const source = apply(before, [change]);

            cache.read(before);
            cache.edit(before, source, [change]);
            const encoded = exact(cache, source);

            if (source !== before) expect(encoded).toBeDefined();
            comparisons += 1;
          }
        }
      }
    }
    console.info("source_json_unicode_receipt", JSON.stringify({ comparisons }));

  });

  it("never separates valid surrogate pairs at chunk boundaries or edit seams", () => {

    for (const boundary of [4_095, 4_096, 8_191, 8_192]) {
      const before = "x".repeat(boundary) + "😀" + "y".repeat(20_000);

      for (const change of [
        { rangeOffset: boundary, rangeLength: 1, text: "" },
        { rangeOffset: boundary + 1, rangeLength: 1, text: "" },
        { rangeOffset: boundary + 1, rangeLength: 0, text: "\n" },
        { rangeOffset: boundary, rangeLength: 2, text: "\udc00\ud800" },
        { rangeOffset: boundary + 2, rangeLength: 0, text: "\ud800\udc00" }
      ]) {
        const cache  = create_source_json();
        const source = apply(before, [change]);

        cache.read(before);
        cache.edit(before, source, [change]);
        expect(exact(cache, source)).toBeDefined();
      }
    }

  });

  it("applies disjoint, adjacent, undo and repeated edits without retaining stale chunks", () => {

    const cache = create_source_json();
    let source  = __large + __large;

    cache.read(source);
    for (let index = 0; index < 80; index += 1) {
      const changes = [

        { rangeOffset: 9_000, rangeLength: index % 2, text: index % 2 ? "" : "😀" },
        { rangeOffset: 9_001, rangeLength: 0, text: '"\\' },
        { rangeOffset: 35_000, rangeLength: 1, text: "\ud800" }

      ];
      const before = source;

      source = apply(source, changes);
      cache.edit(before, source, [...changes].reverse());
      expect(exact(cache, source)).toBeDefined();
      const restored = source.slice(0, source.length - 1);

      cache.edit(source, restored, [{ rangeOffset: source.length - 1, rangeLength: 1, text: "" }]);
      expect(exact(cache, restored)).toBeDefined();
      cache.edit(restored, source, [{ rangeOffset: restored.length, rangeLength: 0, text: source.at(-1)! }]);
      expect(exact(cache, source)).toBeDefined();
    }

  });

  it("returns to original encoding for stale, missing, invalid or incomplete hints", () => {

    const source = __large + "x";
    const valid  = { rangeOffset: __large.length, rangeLength: 0, text: "x" };
    const cases = [

      [],
      [{ ...valid, rangeOffset: -1 }],
      [{ ...valid, rangeOffset: NaN }],
      [{ ...valid, rangeOffset: 1.5 }],
      [{ ...valid, rangeLength: -1 }],
      [{ ...valid, rangeOffset: __large.length + 1 }],
      [{ ...valid, rangeLength: 1 }],
      [{ ...valid, text: "wrong" }],
      [valid, valid],
      [{ ...valid, rangeOffset: 2, rangeLength: 3, text: "xxxxx" }]

    ];

    for (const changes of cases) {
      const cache = create_source_json();

      cache.read(__large);
      cache.edit(__large, source, changes);
      expect(cache.read(source)).toBeUndefined();
    }
    const stale = create_source_json();

    stale.read(__large);
    stale.edit("foreign", source, [valid]);
    expect(stale.read(source)).toBeUndefined();

  });

  it("uses the original serializer for dense replacements, resets and foreign documents", () => {

    const cache = create_source_json();

    cache.read(__large);
    const replacement = __large.replaceAll("a", "b");

    cache.edit(__large, replacement, [{ rangeOffset: 0, rangeLength: __large.length, text: replacement }]);
    expect(cache.read(replacement)).toBeUndefined();
    cache.edit(replacement, replacement + "x", [{ rangeOffset: replacement.length, rangeLength: 0, text: "x" }]);
    expect(exact(cache, replacement + "x")).toBeDefined();
    expect(cache.read(__large)).toBeUndefined();
    cache.edit(__large, __large + "y", []);
    expect(cache.read(__large + "y")).toBeUndefined();

  });

  it("keeps independent editor sources and immutable published JSON values", () => {

    const first  = create_source_json();
    const second = create_source_json();

    first.read(__large);
    second.read(__large);
    first.edit(__large, __large + "x", [{ rangeOffset: __large.length, rangeLength: 0, text: "x" }]);
    const old = exact(first, __large + "x")!;

    expect(second.read(__large)).toBeUndefined();
    first.edit(old.source, old.source + "y", [{ rangeOffset: old.source.length, rangeLength: 0, text: "y" }]);
    expect(exact(first, old.source + "y")).toBeDefined();
    expect(old).toEqual({ source: __large + "x", encoded: JSON.stringify(__large + "x") });

  });

  it("preserves exact session JSON, extra fields and property order with shared encoding", () => {

    const cache  = create_source_json();
    const source = __large + "x";

    cache.read(__large);
    cache.edit(__large, source, [{ rangeOffset: __large.length, rangeLength: 0, text: "x" }]);
    const encoded = exact(cache, source)!;
    const files: workspace_file[] = [

      { id: "first", name: 'name"é.lua', source },
      { source, name: "reordered.lua", id: "second" },
      { id: "third", name: "extra.lua", source, extra: { label: "kept" } } as workspace_file,
      Object.assign(
        Object.create({
          toJSON() {

            return { id: "fourth", name: "inherited.lua", source };

          }
        }),
        { id: "fourth", name: "before.lua", source }
      )

    ];

    for (const file of files) {
      window.localStorage.clear();
      const store = open_session(file);

      store.save(store.session, encoded);
      const base = window.localStorage.getItem(__key)!;

      expect(base).toContain(`"tabs":[${JSON.stringify(file)}]`);
      const next = { ...store.session, tabs: [{ ...file, source: source + "y" }] };

      cache.read(source);
      cache.edit(source, source + "y", [{ rangeOffset: source.length, rangeLength: 0, text: "y" }]);
      store.save(next, exact(cache, source + "y"));
      const revision = JSON.parse(base).revision;

      expect(window.localStorage.getItem(`${__key}.edit.${revision}`)).toBe(
        JSON.stringify({ revision, file: next.tabs[0] })
      );
      expect(open_session(file).session.tabs).toEqual(next.tabs);
    }

  });

  it("ignores encoding for a different source and preserves prior drafts when storage fails", () => {

    const file  = { id: "first", name: "first.lua", source: __large };
    const store = open_session(file);
    const cache = create_source_json();

    cache.read(__large);
    cache.edit(__large, __large + "x", [{ rangeOffset: __large.length, rangeLength: 0, text: "x" }]);
    store.save(store.session, exact(cache, __large + "x"));
    expect(open_session(file).session).toEqual(store.session);
    const snapshot = window.localStorage.getItem(__key);

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {

      throw new DOMException("full", "QuotaExceededError");

    });
    expect(() =>
      store.save({ ...store.session, tabs: [{ ...file, source: __large + "x" }] }, cache.read(__large + "x"))
    ).toThrow("full");
    expect(window.localStorage.getItem(__key)).toBe(snapshot);
    expect(open_session(file).session).toEqual(store.session);

  });

});
