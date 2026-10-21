import { beforeEach, describe, expect, it, vi } from "vitest";

import { create_source_compact, type compact_job } from "../../../../src/landing/scripting/__source_compact";
import { create_compaction } from "../../../../src/landing/scripting/__source_compact_worker";
import { open_session } from "../../../../src/landing/scripting/__workspace_session";
import { __draft_key, load_draft, open_draft } from "../../../../src/landing/games/universal/luavm/__luavm_draft";

const __session_key = "a7omic.luavm.workspace.session.v1";
const __source      = 'aé😀\r\n"\\'.repeat(12_000);

function setup() {

  const messages: compact_job[] = [];
  const worker = {

    postMessage: (job: compact_job) => messages.push(job),
    terminate: vi.fn(),
    onmessage: null as ((event: MessageEvent) => void) | null

  };
  const compact = create_source_compact(() => worker as unknown as Worker);
  const file    = { id: "a", name: "a.lua", source: __source };

  compact.start();
  const session = open_session(file, compact);
  const draft   = open_draft(true, compact);

  session.save(session.session);
  draft.save({ name: file.name, source: file.source, timeout: "Persistent" });

  return { compact, worker, messages, session, draft, file };

}

beforeEach(() => {

  vi.restoreAllMocks();
  window.localStorage.clear();

});

describe("durable editor ranges", () => {

  it("does not downgrade malformed tagged ranges to a legacy file", () => {

    const { file } = setup();
    const raw      = localStorage.getItem(__session_key)!;
    const revision = JSON.parse(raw).revision;
    const key      = `${__session_key}.edit.${revision}`;
    const bad      = JSON.stringify({
      revision,
      format: 2,
      file_id: "wrong",
      file: { ...file, source: "bad" },
      edits: "bad"
    });

    localStorage.setItem(key, bad);
    const store = open_session(file);

    expect(store.error).toBe(true);
    expect(() => store.save(store.session)).toThrow();
    expect(localStorage.getItem(__session_key)).toBe(raw);
    expect(localStorage.getItem(key)).toBe(bad);

  });

  it("rejects effects captured before a newer synchronous edit while allowing an intentional reset", () => {

    const { session, draft, file } = setup();
    const old_draft                = draft.stamp();
    const old_session              = session.stamp();
    const info                     = { document_id: file.id, model_token: {}, before_version: 1, version: 2 };
    const next                     = file.source + "x";
    const changes                  = [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }];

    draft.edit(file.name, "Persistent", file.source, next, changes, info);
    session.edit(file.name, file.source, next, changes, info);
    draft.save_effect({ name: file.name, source: file.source, timeout: "Persistent" }, undefined, old_draft);
    session.save_effect(session.session, undefined, old_session);
    expect(load_draft(true).source).toBe(next);
    expect(open_session(file).session.tabs[0]!.source).toBe(next);
    draft.save_effect({ name: file.name, source: "reset", timeout: "Persistent" }, undefined, draft.stamp());
    session.save_effect(
      { active: file.id, tabs: [{ ...file, source: "reset" }], closed: [] },
      undefined,
      session.stamp()
    );
    expect(load_draft(true).source).toBe("reset");
    expect(open_session(file).session.tabs[0]!.source).toBe("reset");

  });

  it("serializes draft accessors through the legacy serializer without an extra pre-read", () => {

    const store = open_draft();
    let reads   = 0;
    const next = {

      name: "a",
      get source() {

        reads += 1;
        return String(reads);

      },
      timeout: "Persistent"

    };

    store.save(next, { source: "1", encoded: '"1"' });
    expect(JSON.parse(localStorage.getItem(__draft_key)!).source).toBe("1");
    expect(reads).toBe(1);

  });

  it("reloads both writers synchronously after each edit and sharply reduces actual storage units", () => {

    const { draft, session, file } = setup();
    const token                    = {};
    let source                     = file.source;
    let units                      = 0;
    let writes                     = 0;
    const set                      = Storage.prototype.setItem;
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      writes += 1;
      units += value.length;
      set.call(this, key, value);

    });
    for (let index = 0; index < 64; index += 1) {
      const next    = source + "x";
      const changes = [{ rangeOffset: source.length, rangeLength: 0, text: "x" }];
      const info    = { document_id: file.id, model_token: token, before_version: index + 1, version: index + 2 };

      expect(session.edit(file.name, source, next, changes, info)).toBe(true);
      expect(draft.edit(file.name, "Persistent", source, next, changes, info)).toBe(true);
      expect(open_session(file).session.tabs[0]!.source).toBe(next);
      expect(load_draft(true).source).toBe(next);
      // React's subsequent effect must acknowledge the immediate write, not write it again.
      session.save({ active: file.id, tabs: [{ ...file, source: next }], closed: [] });
      draft.save({ name: file.name, source: next, timeout: "Persistent" });
      source = next;
    }
    expect(writes).toBe(128);
    expect(units).toBeLessThan((64 * __source.length * 2) / 20);
    expect(JSON.parse(window.localStorage.getItem(__draft_key)!).revision).toMatch(/^[a-f0-9]{32}$/);

  });

  it("preserves the v1 raw draft and full-file journal for callers without trusted edit metadata", () => {

    const { draft, session, file, compact } = setup();
    compact.stop();
    const next = { name: "a.lua", source: file.source + "x", timeout: "Persistent" };

    draft.save(next);
    expect(window.localStorage.getItem(__draft_key)).toBe(JSON.stringify(next));
    session.save({ active: file.id, tabs: [{ ...file, source: next.source }], closed: [] });
    const revision = JSON.parse(window.localStorage.getItem(__session_key)!).revision;

    expect(JSON.parse(window.localStorage.getItem(`${__session_key}.edit.${revision}`)!)).toEqual({
      revision,
      file: { ...file, source: next.source }
    });

  });

  it("retains the previous durable range when storage fails and resumes with a complete snapshot", () => {

    const { draft, file } = setup();
    const token           = {};
    const next            = file.source + "x";
    const info            = { document_id: file.id, model_token: token, before_version: 1, version: 2 };

    draft.edit(
      file.name,
      "Persistent",
      file.source,
      next,
      [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }],
      info
    );
    const before = Array.from({ length: localStorage.length }, (_, index) => {

      const key = localStorage.key(index)!;
      return [key, localStorage.getItem(key)];

    });
    const deny = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {

      throw new DOMException("denied", "SecurityError");

    });

    expect(() =>
      draft.edit(file.name, "Persistent", next, next + "y", [{ rangeOffset: next.length, rangeLength: 0, text: "y" }], {
        ...info,
        before_version: 2,
        version: 3
      })
    ).toThrow();
    for (const [key, value] of before) expect(localStorage.getItem(key!)).toBe(value);
    expect(load_draft(true).source).toBe(next);
    deny.mockRestore();
    draft.save({ name: file.name, source: next + "y", timeout: "Persistent" });
    expect(load_draft(true).source).toBe(next + "y");

  });

  it("falls back to full replacement when an extra range journal exceeds quota", () => {

    const { session, file } = setup();
    const set               = Storage.prototype.setItem;
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      if (key.includes(".edit.")) throw new DOMException("full", "QuotaExceededError");
      set.call(this, key, value);

    });
    const next = file.source + "x";

    session.edit(file.name, file.source, next, [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }], {
      document_id: file.id,
      model_token: {},
      before_version: 1,
      version: 2
    });
    expect(open_session(file).session.tabs[0]!.source).toBe(next);

  });

  it("blocks damaged versioned draft and workspace journals without overwriting their bytes", () => {

    const { session, draft, file } = setup();
    const next                     = file.source + "x";
    const info                     = { document_id: file.id, model_token: {}, before_version: 1, version: 2 };

    draft.edit(
      file.name,
      "Persistent",
      file.source,
      next,
      [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }],
      info
    );
    session.edit(file.name, file.source, next, [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }], info);
    for (const key of [__draft_key, __session_key]) {
      const revision = JSON.parse(localStorage.getItem(key)!).revision;
      localStorage.setItem(`${key}.edit.${revision}`, "{broken");
    }
    const recovered_draft   = open_draft(true);
    const recovered_session = open_session(file);

    expect(recovered_draft.error).toBe(true);
    expect(recovered_session.error).toBe(true);
    expect(() => recovered_draft.save({ name: file.name, source: "x", timeout: "Persistent" })).toThrow();
    expect(() => recovered_session.save(session.session)).toThrow();
    expect(() => {

      localStorage.setItem(__draft_key, "{broken");
      load_draft();

    }).not.toThrow();

  });

  it("accepts compaction only for the exact durable base and current journal, while reload never waits", () => {

    const { session, file, worker, messages } = setup();
    const next                                = file.source + "x".repeat(8_000);
    const info                                = { document_id: file.id, model_token: {}, before_version: 1, version: 2 };
    const change                              = [{ rangeOffset: file.source.length, rangeLength: 0, text: "x".repeat(8_000) }];

    session.edit(file.name, file.source, next, change, info);
    // escaped payload crosses the compaction threshold, but still fits the bounded journal.
    const next2 = next + "\n".repeat(200);
    session.edit(file.name, next, next2, [{ rangeOffset: next.length, rangeLength: 0, text: "\n".repeat(200) }], {
      ...info,
      before_version: 2,
      version: 3
    });
    expect(open_session(file).session.tabs[0]!.source).toBe(next2);
    expect(messages.length).toBeGreaterThan(0);
    const first_job = messages[0]!;
    const old       = localStorage.getItem(__session_key);
    const run       = create_compaction();
    worker.onmessage!({ data: { id: first_job.id, raw: run(first_job) } } as MessageEvent);
    // any older job is ignored; the coordinator dispatches at most one latest successor.
    if (messages.length > 1) {
      const latest = messages.at(-1)!;
      worker.onmessage!({ data: { id: latest.id, raw: run(latest) } } as MessageEvent);
    }
    expect(open_session(file).session.tabs[0]!.source).toBe(next2);
    expect(localStorage.getItem(__session_key)).not.toBe(old);

  });

  it("ignores a compaction reply after a foreign same-revision journal replacement", () => {

    const { session, file, worker, messages } = setup();
    const next                                = file.source + "\n".repeat(4_100);

    session.edit(
      file.name,
      file.source,
      next,
      [{ rangeOffset: file.source.length, rangeLength: 0, text: "\n".repeat(4_100) }],
      { document_id: file.id, model_token: {}, before_version: 1, version: 2 }
    );
    const job = messages[0]!;
    const old = localStorage.getItem(__session_key);

    localStorage.setItem(
      `${__session_key}.edit.${job.revision}`,
      JSON.stringify({ revision: job.revision, file: { ...file, source: "foreign" } })
    );
    worker.onmessage!({ data: { id: job.id, raw: create_compaction()(job) } } as MessageEvent);
    expect(localStorage.getItem(__session_key)).toBe(old);
    expect(open_session(file).session.tabs[0]!.source).toBe("foreign");

  });

});
