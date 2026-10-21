import type { compact_channel, compact_job } from "./__source_compact";
import { replay_source } from "./__source_journal";

type cached_base = { revision: string; value: Record<string, unknown> };

/**begin create_compaction */
export function create_compaction() {

  const bases = new Map<compact_channel, cached_base>();

  return (job: compact_job) => {

    if (job.channel !== "draft" && job.channel !== "workspace") throw new Error("invalid compact channel");
    if (!/^[a-f0-9]{32}$/.test(job.revision) || !/^[a-f0-9]{32}$/.test(job.fresh))
      throw new Error("invalid compact revision");
    if (job.base !== undefined) bases.set(job.channel, { revision: job.revision, value: JSON.parse(job.base) });
    const cached = bases.get(job.channel);
    const edit   = JSON.parse(job.edit);

    if (
      !cached ||
      cached.revision !== job.revision ||
      cached.value.revision !== job.revision ||
      edit.revision !== job.revision
    )
      throw new Error("compact base changed");
    const value = cached.value;

    if (job.channel === "draft") {
      if (typeof value.source !== "string") throw new Error("invalid compact draft");

      return JSON.stringify({ ...value, revision: job.fresh, source: replay_source(value.source, edit) });
    }
    const tabs = value.tabs as Array<{ id: string; source: string }>;
    const file = tabs?.find((item) => item.id === value.active);

    if (!file || tabs.filter((item) => item.id === value.active).length !== 1 || edit.file_id !== file.id)
      throw new Error("invalid compact workspace");
    const source = replay_source(file.source, edit);

    return JSON.stringify({
      ...value,
      revision: job.fresh,
      tabs: tabs.map((item) => (item === file ? { ...item, source } : item))
    });

  };

}

const __compact = create_compaction();

if (typeof document === "undefined" && typeof self !== "undefined")
  self.onmessage = (event: MessageEvent<compact_job>) => {

    try {
      self.postMessage({ id: event.data.id, raw: __compact(event.data) });
    } catch {
      self.postMessage({ id: event.data?.id, raw: null });
    }

  };
