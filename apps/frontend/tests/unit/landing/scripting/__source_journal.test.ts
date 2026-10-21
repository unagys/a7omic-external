import { describe, expect, it } from "vitest";

import { create_source_journal, plain_record, replay_source } from "../../../../src/landing/scripting/__source_journal";
import type { source_edit, source_edit_info } from "../../../../src/landing/scripting/__source_stats";

function apply(source: string, changes: readonly source_edit[]) {

  for (const change of [...changes].sort((left, right) => right.rangeOffset - left.rangeOffset))
    source = source.slice(0, change.rangeOffset) + change.text + source.slice(change.rangeOffset + change.rangeLength);

  return source;

}

describe("source range journal", () => {

  it("replays multi-cursor edits, undo and split UTF16 exactly without an edit history", () => {

    const base        = 'a\r\n"\\é😀\ud800'.repeat(2_000);
    const journal     = create_source_journal(base);
    const model_token = {};
    let source        = base;
    const changes = [

      { rangeOffset: 2, rangeLength: 3, text: "\udfff\r\n" },
      { rangeOffset: 100, rangeLength: 1, text: '"\\😀' }

    ];
    const next  = apply(source, changes);
    const first = journal.edit(source, next, changes, {
      document_id: "a",
      model_token,
      before_version: 1,
      version: 2
    })!;

    expect(replay_source(base, first.journal)).toBe(next);
    first.accept();
    source = next;
    const undo = [

      { rangeOffset: 2, rangeLength: 3, text: base.slice(2, 5) },
      { rangeOffset: 100, rangeLength: 4, text: base.slice(100, 101) }

    ];
    const undone = apply(source, undo);
    const second = journal.edit(source, undone, undo, {
      document_id: "a",
      model_token,
      before_version: 2,
      version: 3
    })!;

    expect(undone).toBe(base);
    expect(replay_source(base, second.journal)).toBe(base);
    expect(second.journal.edits).toEqual([]);

  });

  it("matches an independent whole-string oracle across 12800 deterministic edits", () => {

    let seed        = 0x34ab921;
    let comparisons = 0;
    const random = () => {

      seed = (Math.imul(seed, 1_664_525) + 1_013_904_223) >>> 0;
      return seed;

    };
    const texts = ["", "x", "\r\n", "😀", "\ud800", "\udfff", '"\\', "é"];

    for (let run = 0; run < 64; run += 1) {
      let base    = "-- é😀\r\n".repeat(2_000);
      let source  = base;
      let journal = create_source_journal(base);
      const token = {};

      for (let step = 0; step < 200; step += 1) {
        const offset = random() % source.length;
        const edits = [

          {
            rangeOffset: offset,
            rangeLength: Math.min(random() % 5, source.length - offset),
            text: texts[random() % texts.length]!
          }

        ];
        const next  = apply(source, edits);
        const value = journal.edit(source, next, edits, {
          document_id: "a",
          model_token: token,
          before_version: step + 1,
          version: step + 2
        });

        if (!value) {
          base = next;
          journal = create_source_journal(base);
        } else {
          expect(replay_source(base, JSON.parse(value.encoded))).toBe(next);
          expect(value.encoded.length).toBeLessThanOrEqual(16_384);
          expect(value.journal.edits.length).toBeLessThanOrEqual(64);
          value.accept();
          comparisons += 1;
        }
        source = next;
      }
    }
    expect(comparisons).toBeGreaterThan(12_000);

  });

  it("does not accept failed candidates, changed models, version gaps or a false unchanged range", () => {

    const base                   = "a".repeat(10_000);
    const journal                = create_source_journal(base);
    const token                  = {};
    const change                 = [{ rangeOffset: 1, rangeLength: 0, text: "x" }];
    const next                   = apply(base, change);
    const info: source_edit_info = { document_id: "a", model_token: token, before_version: 1, version: 2 };

    expect(journal.edit(base, next, change, info)).toBeDefined();
    expect(journal.edit(base, next, change, info)).toBeDefined();
    expect(journal.edit(base, "z" + next.slice(1), change, info)).toBeUndefined();
    journal.edit(base, next, change, info)!.accept();
    expect(journal.edit(next, apply(next, change), change, { ...info, before_version: 3, version: 4 })).toBeUndefined();
    expect(
      journal.edit(next, apply(next, change), change, { ...info, model_token: {}, before_version: 2, version: 3 })
    ).toBeUndefined();
    expect(
      journal.edit(next, apply(next, change), change, { ...info, document_id: "b", before_version: 2, version: 3 })
    ).toBeUndefined();
    expect(
      journal.edit(next, apply(next, change), change, {
        ...info,
        before_version: Number.MAX_SAFE_INTEGER,
        version: Number.MAX_SAFE_INTEGER + 1
      })
    ).toBeUndefined();

  });

  it("bounds dense edits and rejects malformed persisted ranges", () => {

    const base = "a".repeat(30_000);
    const edit = [{ rangeOffset: 1, rangeLength: 0, text: "x".repeat(16_385) }];

    expect(
      create_source_journal(base).edit(base, apply(base, edit), edit, {
        document_id: "a",
        model_token: {},
        before_version: 1,
        version: 2
      })
    ).toBeUndefined();
    for (const edits of [
      [{ rangeOffset: -1, rangeLength: 0, text: "a" }],
      [
        { rangeOffset: 2, rangeLength: 4, text: "" },
        { rangeOffset: 3, rangeLength: 0, text: "" }
      ],
      [{ rangeOffset: 30_000, rangeLength: 1, text: "" }]
    ])
      expect(() =>
        replay_source(base, { format: 2, base_length: base.length, source_length: base.length, edits })
      ).toThrow();
    expect(() => replay_source(base, { format: 2, base_length: 3, source_length: 3, edits: [] })).toThrow();
    expect(() =>
      replay_source(base, { format: 2, base_length: base.length, source_length: base.length + 1, edits: [] })
    ).toThrow();

  });

  it("rejects getters, serialization hooks, extra fields and nonplain records without invoking them", () => {

    let reads = 0;
    const file = {

      id: "a",
      name: "a.lua",
      get source() {

        reads += 1;
        return "a";

      }

    };

    expect(plain_record(file, ["id", "name", "source"])).toBe(false);
    expect(reads).toBe(0);
    expect(
      plain_record(
        {
          id: "a",
          name: "a",
          source: "a",
          toJSON() {

            return "x";

          }
        },
        ["id", "name", "source"]
      )
    ).toBe(false);
    expect(
      plain_record(Object.assign(Object.create(null), { id: "a", name: "a", source: "a" }), ["id", "name", "source"])
    ).toBe(false);

  });

});
