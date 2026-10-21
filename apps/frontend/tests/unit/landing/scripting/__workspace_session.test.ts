import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  open_session,
  valid_file,
  type workspace_file,
  type workspace_session
} from "../../../../src/landing/scripting/__workspace_session";
import { create_source_compact } from "../../../../src/landing/scripting/__source_compact";

const __key    = "a7omic.luavm.workspace.session.v1";
const __first  = { id: "first", name: "first.lua", source: "print('first')", extra: { label: "kept" } };
const __second = { id: "second", name: "second.lua", source: "print('second')" };

function seed(tabs: workspace_file[] = [__first, __second], closed: workspace_file[] = []) {

  const session = { tabs, active: tabs[0]!.id, closed };

  window.localStorage.setItem(__key, JSON.stringify(session));
  return session;

}

function edit(session: workspace_session, source: string) {

  return { ...session, tabs: session.tabs.map((file) => (file.id === session.active ? { ...file, source } : file)) };

}

function journal_key() {

  const saved = JSON.parse(window.localStorage.getItem(__key)!);

  return `${__key}.edit.${saved.revision}`;

}

function restored() {

  const store = open_session(__first);

  expect(store.error).toBe(false);
  return store.session;

}

beforeEach(() => window.localStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe("workspace session edits", () => {

  it("reloads successfully saved large versioned open and closed buffers without truncation", () => {

    const large  = { ...__first, source: "a".repeat(256 * 1_024 + 1) };
    const closed = { ...__second, source: "b".repeat(1_024 * 1_024 + 1) };
    const next   = { active: large.id, tabs: [large], closed: [closed] };
    const store  = open_session(__first);

    store.save(next);
    expect(restored()).toEqual(next);
    expect(restored().tabs[0]!.source).toHaveLength(large.source.length);
    expect(restored().closed[0]!.source).toHaveLength(closed.source.length);

  });

  it("reloads oversized versioned legacy full-file edit journals exactly", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    const snapshot = window.localStorage.getItem(__key);
    const next     = edit(store.session, "a".repeat(1_024 * 1_024 + 1));

    store.save(next);
    expect(window.localStorage.getItem(__key)).toBe(snapshot);
    expect(restored()).toEqual(next);

  });

  it("keeps library and unversioned legacy source filters at their original boundary", () => {

    const exact = { ...__first, source: "a".repeat(256 * 1_024) };
    const large = { ...__second, source: "a".repeat(256 * 1_024 + 1) };

    expect(valid_file(exact)).toBe(true);
    expect(valid_file(large)).toBe(false);
    window.localStorage.setItem(
      __key,
      JSON.stringify({
        active: large.id,
        tabs: [large, null, exact, { ...__first, source: 3 }],
        closed: [large, __second]
      })
    );
    const store = open_session(__first);

    expect(store.error).toBe(false);
    expect(store.session.tabs).toEqual([exact]);
    expect(store.session.active).toBe(exact.id);
    expect(store.session.closed).toEqual([__second]);

  });

  it("keeps bounded format2 edits active across the former 256Ki UTF16 reload boundary", () => {

    const file    = { id: "first", name: "first.lua", source: "a".repeat(256 * 1_024) };
    const compact = create_source_compact(() => ({ postMessage() {}, terminate() {} }) as unknown as Worker);

    compact.start();
    const store = open_session(file, compact);

    store.save(store.session);
    const snapshot = window.localStorage.getItem(__key);
    const next     = file.source + "xx";

    store.edit(file.name, file.source, next, [{ rangeOffset: file.source.length, rangeLength: 0, text: "xx" }], {
      document_id: file.id,
      model_token: {},
      before_version: 1,
      version: 2
    });
    expect(window.localStorage.getItem(__key)).toBe(snapshot);
    expect(JSON.parse(window.localStorage.getItem(journal_key())!).format).toBe(2);
    expect(restored().tabs[0]!.source).toBe(next);
    compact.stop();

  });

  it("uses a complete snapshot above the bounded 1Mi UTF16 range limit and rejects an oversized range", () => {

    const file    = { id: "first", name: "first.lua", source: "a".repeat(1_024 * 1_024) };
    const compact = create_source_compact(() => ({ postMessage() {}, terminate() {} }) as unknown as Worker);

    compact.start();
    const store = open_session(file, compact);

    store.save(store.session);
    const snapshot = window.localStorage.getItem(__key);
    const next     = file.source + "x";

    store.edit(file.name, file.source, next, [{ rangeOffset: file.source.length, rangeLength: 0, text: "x" }], {
      document_id: file.id,
      model_token: {},
      before_version: 1,
      version: 2
    });
    expect(window.localStorage.getItem(__key)).not.toBe(snapshot);
    expect(restored().tabs[0]!.source).toBe(next);
    const revision = JSON.parse(window.localStorage.getItem(__key)!).revision;
    const raw      = window.localStorage.getItem(__key);
    const bad      = JSON.stringify({
      revision,
      file_id: file.id,
      format: 2,
      base_length: next.length,
      source_length: next.length,
      edits: []
    });

    window.localStorage.setItem(journal_key(), bad);
    const recovery = open_session(file);

    expect(recovery.error).toBe(true);
    expect(() => recovery.save(recovery.session)).toThrow();
    expect(window.localStorage.getItem(__key)).toBe(raw);
    expect(window.localStorage.getItem(journal_key())).toBe(bad);
    compact.stop();

  });

  it("preserves CRLF, non-ASCII and split surrogates when a range crosses the legacy limit", () => {

    const file    = { id: "first", name: "first.lua", source: "😀".repeat(131_071) + "\ud800" };
    const compact = create_source_compact(() => ({ postMessage() {}, terminate() {} }) as unknown as Worker);

    compact.start();
    const store = open_session(file, compact);

    store.save(store.session);
    const text = '\udfff\r\n"';
    const next = file.source + text;

    store.edit(file.name, file.source, next, [{ rangeOffset: file.source.length, rangeLength: 0, text }], {
      document_id: file.id,
      model_token: {},
      before_version: 1,
      version: 2
    });
    expect(restored().tabs[0]!.source).toBe(next);
    expect(restored().tabs[0]!.source.length).toBe(next.length);
    compact.stop();

  });

  it("imports legacy buffers, keeps extra fields and publishes each edit immediately", () => {

    const original = seed([__first, __second], [{ id: "closed", name: "closed.lua", source: "closed" }]);
    const store    = open_session(__first);

    expect(store.session).toEqual(original);
    store.save(store.session);
    const snapshot   = window.localStorage.getItem(__key);
    const first_edit = edit(store.session, 'first edit "é\n');

    store.save(first_edit);
    expect(window.localStorage.getItem(__key)).toBe(snapshot);
    expect(restored()).toEqual(first_edit);
    const second_edit = edit(first_edit, __first.source);

    store.save(second_edit);
    expect(restored()).toEqual(second_edit);
    expect(restored().tabs[0]).toHaveProperty("extra", { label: "kept" });

  });

  it("preserves legacy filtering, active fallback and the open/closed bounds", () => {

    const tabs   = Array.from({ length: 26 }, (_, index) => ({ ...__first, id: `tab-${index}` }));
    const closed = Array.from({ length: 12 }, (_, index) => ({ ...__second, id: `closed-${index}` }));

    window.localStorage.setItem(__key, JSON.stringify({ tabs: [null, ...tabs], active: "missing", closed }));
    const store = open_session(__first);

    expect(store.session.tabs).toEqual(tabs.slice(0, 24));
    expect(store.session.active).toBe("tab-0");
    expect(store.session.closed).toEqual(closed.slice(-10));
    store.save(store.session);
    expect(restored()).toEqual(store.session);

  });

  it("commits tab switches, inactive edits, close and reopen as complete snapshots", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    const changed = edit(store.session, "changed");

    store.save(changed);
    const old_journal = journal_key();
    const selected    = { ...changed, active: __second.id };

    store.save(selected);
    expect(restored()).toEqual(selected);
    expect(window.localStorage.getItem(old_journal)).toBeNull();
    const inactive_edit = { ...selected, tabs: [{ ...changed.tabs[0]!, source: "inactive edit" }, __second] };

    store.save(inactive_edit);
    expect(restored()).toEqual(inactive_edit);
    const closed = { tabs: [inactive_edit.tabs[0]!], active: __first.id, closed: [__second] };

    store.save(closed);
    expect(restored()).toEqual(closed);
    store.save({ ...inactive_edit, closed: [] });
    expect(restored()).toEqual({ ...inactive_edit, closed: [] });

  });

  it("keeps the last complete edited session if a structural commit fails", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    const changed = edit(store.session, "saved before closing");

    store.save(changed);
    const closed = { tabs: [__second], active: __second.id, closed: [changed.tabs[0]!] };
    const write  = Storage.prototype.setItem;
    const failed = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      if (key === __key) throw new DOMException("full", "QuotaExceededError");
      write.call(this, key, value);

    });

    expect(() => store.save(closed)).toThrow("full");
    expect(restored()).toEqual(changed);
    failed.mockRestore();
    store.save(closed);
    expect(restored()).toEqual(closed);

  });

  it("falls back to a full replacement when an additional edit journal cannot fit", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    const write = Storage.prototype.setItem;
    const writes = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      if (key.startsWith(`${__key}.edit.`)) throw new DOMException("extra key cannot fit", "QuotaExceededError");
      write.call(this, key, value);

    });
    const changed = edit(store.session, "replacement fits");

    store.save(changed);
    expect(restored()).toEqual(changed);
    expect(writes.mock.calls.map(([key]) => key === __key)).toEqual([false, true]);

  });

  it("keeps the prior journal and propagates failure when both writes are denied", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    const saved = edit(store.session, "saved");

    store.save(saved);
    const key     = journal_key();
    const journal = window.localStorage.getItem(key);

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {

      throw new DOMException("full", "QuotaExceededError");

    });
    expect(() => store.save(edit(saved, "not persisted"))).toThrow("full");
    expect(window.localStorage.getItem(key)).toBe(journal);
    expect(restored()).toEqual(saved);

  });

  it("cannot replay an old edit when cleanup fails and source returns to its earlier value", () => {

    seed();
    const store = open_session(__first);

    store.save(store.session);
    store.save(edit(store.session, "newer text"));
    const old_journal = journal_key();
    const old_value   = window.localStorage.getItem(old_journal);

    vi.spyOn(Storage.prototype, "removeItem").mockImplementation(() => {

      throw new DOMException("cleanup denied", "SecurityError");

    });
    const returned = { ...store.session, active: __second.id };

    store.save(returned);
    expect(window.localStorage.getItem(old_journal)).toBe(old_value);
    expect(journal_key()).not.toBe(old_journal);
    expect(restored()).toEqual(returned);

  });

  it.each(["{", JSON.stringify({ revision: "wrong", file: __first })])(
    "keeps damaged journal bytes and refuses silent replacement: %s",
    (broken) => {

      seed();
      const original = open_session(__first);

      original.save(original.session);
      const key = journal_key();

      window.localStorage.setItem(key, broken);
      const store = open_session(__first);

      expect(store.error).toBe(true);
      expect(() => store.save(edit(store.session, "fallback overwrite"))).toThrow("recovery required");
      expect(window.localStorage.getItem(key)).toBe(broken);

    }
  );

  it("preserves a malformed versioned base instead of overwriting it with fallback content", () => {

    const broken = `{"revision":"${"a".repeat(32)}",`;

    window.localStorage.setItem(__key, broken);
    const store = open_session(__first);

    expect(store.error).toBe(true);
    expect(() => store.save(store.session)).toThrow("recovery required");
    expect(window.localStorage.getItem(__key)).toBe(broken);

  });

  it("retries one replaced base during reload before allowing autosave", () => {

    seed();
    const writer = open_session(__first);

    writer.save(writer.session);
    writer.save(edit(writer.session, "journal source"));
    const old_key  = journal_key();
    const read     = Storage.prototype.getItem;
    let replaced   = false;
    const selected = { ...writer.session, active: __second.id };

    vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key) {

      if (!replaced && key === old_key) {
        replaced = true;
        writer.save(selected);
      }
      return read.call(this, key);

    });
    const reader = open_session(__first);

    expect(replaced).toBe(true);
    expect(reader.error).toBe(false);
    expect(reader.session).toEqual(selected);
    reader.save(reader.session);
    expect(restored()).toEqual(selected);

  });

  it("handles another window publishing a base during the journal write without dangling references", () => {

    seed();
    const first = open_session(__first);

    first.save(first.session);
    const second    = open_session(__first);
    const write     = Storage.prototype.setItem;
    let interrupted = false;

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      write.call(this, key, value);
      if (!interrupted && key.startsWith(`${__key}.edit.`)) {
        interrupted = true;
        second.save({ ...second.session, active: __second.id });
      }

    });
    const changed = edit(first.session, "first window edit");

    first.save(changed);
    expect(interrupted).toBe(true);
    expect(restored()).toEqual(changed);
    const later = edit(second.session, "second window edit");

    second.save(later);
    expect(restored()).toEqual(later);

  });

});
