export type compact_channel = "draft" | "workspace";
export type compact_job = {
  id: number;
  channel: compact_channel;
  revision: string;
  fresh: string;
  base?: string;
  edit: string;
};
export type source_compact = ReturnType<typeof create_source_compact>;

type request = { job: compact_job; base: string; done: (raw: string, fresh: string) => void };

/**begin create_source_compact */
export function create_source_compact(
  make_worker = () => new Worker(new URL("./__source_compact_worker.ts", import.meta.url), { type: "module" })
) {

  let worker: Worker | null = null;
  let busy: request | null  = null;
  let sequence              = 0;
  let turn: compact_channel = "draft";
  const pending             = new Map<compact_channel, request>();
  const sent                = new Map<compact_channel, string>();
  const current             = new Map<compact_channel, number>();

  function stop() {

    worker?.terminate();
    worker = null;
    busy = null;
    pending.clear();
    sent.clear();
    current.clear();

  }

  function dispatch() {

    if (!worker || busy || !pending.size) return;
    const channel = pending.has(turn) ? turn : turn === "draft" ? "workspace" : "draft";
    const next    = pending.get(channel)!;

    pending.delete(channel);
    turn = channel === "draft" ? "workspace" : "draft";
    busy = next;
    const job = { ...next.job, ...(sent.get(channel) === next.job.revision ? {} : { base: next.base }) };

    try {
      worker.postMessage(job);
      sent.set(channel, job.revision);
    } catch {
      stop();
    }

  }

  function start() {

    if (worker) return;
    try {
      const active = make_worker();

      worker = active;
      active.onerror = () => {

        if (worker === active) stop();

      };
      active.onmessageerror = () => {

        if (worker === active) stop();

      };
      active.onmessage = (event: MessageEvent<{ id: number; raw?: string }>) => {

        if (worker !== active || !busy || event.data?.id !== busy.job.id) return;
        const finished = busy;

        busy = null;
        if (typeof event.data.raw !== "string") {
          stop();
          return;
        }
        try {
          if (current.get(finished.job.channel) === finished.job.id) finished.done(event.data.raw, finished.job.fresh);
        } finally {
          dispatch();
        }

      };
    } catch {
      stop();
    }

  }

  function invalidate(channel: compact_channel) {

    pending.delete(channel);
    current.delete(channel);
    // keep the physical slot busy until its reply or worker termination.

  }

  function request(
    channel: compact_channel,
    revision: string,
    fresh: string,
    base: string,
    edit: string,
    done: (raw: string, fresh: string) => void
  ) {

    if (!worker) return false;
    const job: compact_job = { id: ++sequence, channel, revision, fresh, edit };

    current.set(channel, job.id);
    pending.set(channel, { job, base, done });
    dispatch();

    return true;

  }

  return { start, stop, invalidate, request, available: () => worker !== null };

}
