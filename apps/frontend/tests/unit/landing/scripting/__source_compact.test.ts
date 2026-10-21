import { describe, expect, it, vi } from "vitest";

import { create_source_compact, type compact_job } from "../../../../src/landing/scripting/__source_compact";
import { create_compaction } from "../../../../src/landing/scripting/__source_compact_worker";

class FakeWorker {
  messages: compact_job[] = [];
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: (() => void) | null = null;
  onmessageerror: (() => void) | null = null;
  terminate = vi.fn();
  postMessage(job: compact_job) {

    this.messages.push(job);

  }
}

describe("source compaction ownership", () => {

  it("keeps one physical job plus the latest pending request per channel and ignores foreign replies", () => {

    const worker  = new FakeWorker();
    const compact = create_source_compact(() => worker as unknown as Worker);
    const done    = vi.fn();
    const request = (channel: "draft" | "workspace", edit: string) =>
      compact.request(channel, "a".repeat(32), "b".repeat(32), "base", edit, done);

    compact.start();
    request("draft", "1");
    compact.invalidate("draft");
    for (let index = 0; index < 100; index += 1) request("draft", String(index));
    request("workspace", "latest workspace");
    expect(worker.messages).toHaveLength(1);
    worker.onmessage!({ data: { id: 99_999, raw: "wrong" } } as MessageEvent);
    expect(worker.messages).toHaveLength(1);
    worker.onmessage!({ data: { id: worker.messages[0]!.id, raw: "obsolete" } } as MessageEvent);
    expect(done).not.toHaveBeenCalled();
    expect(worker.messages[1]!.channel).toBe("workspace");
    worker.onmessage!({ data: { id: worker.messages[1]!.id, raw: "workspace" } } as MessageEvent);
    expect(worker.messages[2]!.edit).toBe("99");
    expect(worker.messages[2]!.base).toBeUndefined();
    worker.onmessage!({ data: { id: worker.messages[2]!.id, raw: "draft" } } as MessageEvent);
    expect(done.mock.calls.map((call) => call[0])).toEqual(["workspace", "draft"]);
    compact.stop();
    expect(worker.terminate).toHaveBeenCalledOnce();

  });

  it("terminates failed workers and fences replies from a previous StrictMode lifetime", () => {

    const first   = new FakeWorker();
    const second  = new FakeWorker();
    const workers = [first, second];
    const compact = create_source_compact(() => workers.shift()! as unknown as Worker);
    const done    = vi.fn();

    compact.start();
    compact.request("draft", "a".repeat(32), "b".repeat(32), "base", "edit", done);
    const old_reply = first.onmessage!;
    compact.stop();
    compact.start();
    compact.request("draft", "a".repeat(32), "c".repeat(32), "base", "new", done);
    old_reply({ data: { id: first.messages[0]!.id, raw: "old" } } as MessageEvent);
    expect(done).not.toHaveBeenCalled();
    second.onerror!();
    expect(second.terminate).toHaveBeenCalledOnce();
    expect(compact.available()).toBe(false);
    expect(compact.request("draft", "a", "b", "base", "edit", done)).toBe(false);

  });

  it("replays the same bounded range format in the worker and caches only its matching revision", () => {

    const compact  = create_compaction();
    const source   = "a".repeat(9_000);
    const revision = "a".repeat(32);
    const fresh    = "b".repeat(32);
    const journal = {

      revision,
      format: 2,
      base_length: source.length,
      source_length: source.length + 1,
      edits: [{ rangeOffset: 4, rangeLength: 0, text: "😀".slice(0, 1) }]

    };
    const job: compact_job = {

      id: 1,
      channel: "draft",
      revision,
      fresh,
      base: JSON.stringify({ revision, name: "a", source, timeout: "Persistent" }),
      edit: JSON.stringify(journal)

    };

    expect(JSON.parse(compact(job)).source).toBe(source.slice(0, 4) + "\ud83d" + source.slice(4));
    const { base: ignored, ...cached_job } = job;
    expect(ignored).toBeDefined();
    expect(JSON.parse(compact(cached_job)).revision).toBe(fresh);
    expect(() => compact({ ...cached_job, revision: "c".repeat(32) })).toThrow();
    expect(() => compact({ ...job, edit: JSON.stringify({ ...journal, revision: fresh }) })).toThrow();

  });

});
