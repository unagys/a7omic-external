import { describe, expect, it, vi } from "vitest";

import { create_source_stats, type source_edit } from "../../../../src/landing/scripting/__source_stats";

function measure(source: string) {

  return { bytes: new TextEncoder().encode(source).byteLength, lines: source.split("\n").length };

}

function apply_edits(source: string, changes: readonly source_edit[]) {

  for (const change of [...changes].sort((first, second) => second.rangeOffset - first.rangeOffset)) {
    source = source.slice(0, change.rangeOffset) + change.text + source.slice(change.rangeOffset + change.rangeLength);
  }
  return source;

}

describe("incremental source stats", () => {

  it("keeps exact initial bytes and lines and reuses the current value", () => {

    const counter = create_source_stats();
    for (const source of ["", "\r\n", "é한😀\n\uD800\uDC00\uDC00", "a\r\rb\n"]) {
      const stats = counter.read(source);

      expect(stats).toEqual(measure(source));
      expect(counter.read(source)).toBe(stats);
    }

  });

  it("matches the full encoder across every small unicode replacement", () => {

    const alphabet = ["a", "\n", "é", "\uD800", "\uDC00"];
    const texts    = [""];
    let level      = [""];
    for (let length = 1; length <= 3; length += 1) {
      level = level.flatMap((text) => alphabet.map((character) => text + character));
      texts.push(...level);
    }
    let comparisons = 0;
    for (const before of texts) {
      for (let from = 0; from <= before.length; from += 1) {
        for (let to = from; to <= before.length; to += 1) {
          for (const text of ["", "a", "\n", "é", "\uD800", "\uDC00", "😀"]) {
            for (const padding of ["", "x".repeat(64)]) {
              const counter = create_source_stats();
              const initial = padding + before + padding;
              const changes = [{ rangeOffset: padding.length + from, rangeLength: to - from, text }];
              const source  = apply_edits(initial, changes);

              counter.read(initial);
              counter.edit(initial, source, changes);
              expect(counter.read(source)).toEqual(measure(source));
              comparisons += 1;
            }
          }
        }
      }
    }
    console.info("source_stats_unicode_receipt", JSON.stringify({ comparisons }));

  });

  it("merges neighboring edits when surrogate pairs cross their boundaries", () => {

    for (const before of ["\uD800a\uDC00", "a\uD800\uDC00b", "\uD800\uDC00\uD800\uDC00", "\r\n\n\r", "aaaa"]) {
      for (const first of ["", "\uD800", "\uDC00", "😀", "\n"]) {
        for (const second of ["", "\uD800", "\uDC00", "😀", "\n"]) {
          const changes = [

            { rangeOffset: 2, rangeLength: 1, text: second },
            { rangeOffset: 1, rangeLength: 1, text: first }

          ];
          const initial = "x".repeat(64) + before + "x".repeat(64);
          const shifted = changes.map((change) => ({ ...change, rangeOffset: change.rangeOffset + 64 }));
          const source  = apply_edits(initial, shifted);
          const counter = create_source_stats();

          counter.read(initial);
          counter.edit(initial, source, shifted);
          expect(counter.read(source)).toEqual(measure(source));
        }
      }
    }

  });

  it("handles disjoint multi-cursor edits and offset shifts", () => {

    const before = "ab😀c\n\uD800--xxxxxxxxxxxxxxxxxxxx--\uDC00d\n";
    const changes = [

      { rangeOffset: before.length, rangeLength: 0, text: "😀\n" },
      { rangeOffset: 27, rangeLength: 2, text: "\uD800" },
      { rangeOffset: 9, rangeLength: 1, text: "\n\uDC00é" },
      { rangeOffset: 1, rangeLength: 2, text: "" }

    ];
    const source  = apply_edits(before, changes);
    const counter = create_source_stats();

    counter.read(before);
    counter.edit(before, source, changes);
    expect(counter.read(source)).toEqual(measure(source));

  });

  it("recounts foreign documents and stale starting text", () => {

    const counter = create_source_stats();

    counter.read("initial");
    counter.edit("another", "é😀\n", [{ rangeOffset: 0, rangeLength: 7, text: "é😀\n" }]);
    expect(counter.read("é😀\n")).toEqual(measure("é😀\n"));
    expect(counter.read("initial")).toEqual(measure("initial"));
    counter.edit("initial", "", [{ rangeOffset: 0, rangeLength: 7, text: "" }]);
    expect(counter.read("")).toEqual({ bytes: 0, lines: 1 });

  });

  it("recounts incomplete, invalid or overlapping change ranges", () => {

    for (const changes of [
      [],
      [{ rangeOffset: -1, rangeLength: 0, text: "é" }],
      [{ rangeOffset: 0, rangeLength: -1, text: "é" }],
      [{ rangeOffset: 0.5, rangeLength: 1, text: "é" }],
      [{ rangeOffset: 4, rangeLength: 1, text: "é" }],
      [{ rangeOffset: 0, rangeLength: 5, text: "é" }],
      [
        { rangeOffset: 0, rangeLength: 2, text: "é" },
        { rangeOffset: 1, rangeLength: 1, text: "" }
      ],
      [{ rangeOffset: 0, rangeLength: 0, text: "" }]
    ]) {
      const counter = create_source_stats();

      counter.read("abc");
      counter.edit("abc", "é😀\n", changes);
      expect(counter.read("é😀\n")).toEqual(measure("é😀\n"));
    }

  });

  it("supports repeated edits and undo without retaining a metrics history", () => {

    const counter = create_source_stats();
    let source    = "\uD800";

    counter.read(source);
    for (const text of ["\uDC00", "\n", "é", "😀", "\r\n"]) {
      const before  = source;
      const changes = [{ rangeOffset: source.length, rangeLength: 0, text }];

      source = apply_edits(source, changes);
      counter.edit(before, source, changes);
      expect(counter.read(source)).toEqual(measure(source));
      const undo = [{ rangeOffset: before.length, rangeLength: text.length, text: "" }];

      counter.edit(source, before, undo);
      source = before;
      expect(counter.read(source)).toEqual(measure(source));
    }

  });

  it("does not encode or split the full source during large-document typing", () => {

    const counter = create_source_stats();
    const encode  = vi.spyOn(TextEncoder.prototype, "encode");
    const split   = vi.spyOn(String.prototype, "split");
    let source    = "-- é😀\n".repeat(20_000);

    try {
      const initial = counter.read(source);
      encode.mockClear();
      split.mockClear();
      for (let index = 0; index < 24; index += 1) {
        const before = source;

        source += "x";
        counter.edit(before, source, [{ rangeOffset: before.length, rangeLength: 0, text: "x" }]);
      }
      const stats = counter.read(source);

      expect(stats).toEqual({ bytes: initial.bytes + 24, lines: initial.lines });
      expect(encode).not.toHaveBeenCalled();
      expect(split).not.toHaveBeenCalled();
    } finally {
      encode.mockRestore();
      split.mockRestore();
    }

  });

  it("keeps counters private to each mounted owner", () => {

    const first  = create_source_stats();
    const second = create_source_stats();
    const stable = second.read("unchanged");

    first.read("");
    first.edit("", "😀", [{ rangeOffset: 0, rangeLength: 0, text: "😀" }]);
    expect(first.read("😀")).toEqual({ bytes: 4, lines: 1 });
    expect(second.read("unchanged")).toBe(stable);

  });

  it("uses the native full counter when replacement ranges cover the document", () => {

    const before  = "-- é😀\n".repeat(20_000);
    const source  = "-- 한글\n".repeat(20_000);
    const counter = create_source_stats();
    const encode  = vi.spyOn(TextEncoder.prototype, "encode");

    try {
      counter.read(before);
      encode.mockClear();
      counter.edit(before, source, [{ rangeOffset: 0, rangeLength: before.length, text: source }]);
      expect(encode).toHaveBeenCalledExactlyOnceWith(source);
      const result = counter.read(source);
      expect(result).toEqual(measure(source));
    } finally {
      encode.mockRestore();
    }

  });

});
