import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

import { get_runtime_mode, invoke_backend } from "./bridge/__bridge";

export type runtime_lane = {
  deadline_misses: number;
  p50_us: number;
  p95_us: number;
  p99_us: number;
  samples: number;
};

type system_metric = { available: boolean; value: number | null };

export type parry_trace_status = {
  dropped: number;
  revision?: number;
  version?: string | null;
  binary_sha256?: string | null;
  settings_revision?: number | null;
  settings_sha256?: string | null;
  enabled: boolean;
  error: string | null;
  file: string | null;
  submitted: number;
  written: number;
};

export type performance_alert = {
  level: "critical" | "normal" | "warning";
  metric: string;
  recovery: boolean;
  threshold: number;
  timestamp_ms: number;
  value: number;
};

export type runtime_perf = {
  alerts?: performance_alert[];
  auto_parry_trace?: parry_trace_status;
  present_render?: runtime_lane;
  coalesced_events: number;
  control: runtime_lane;
  dropped_frames: number;
  gpu?: system_metric;
  gpu_memory_mb?: system_metric;
  maintenance: runtime_lane;
  output_intent_age_ms: number | null;
  ping_ms: number | null;
  present_fps: number;
  present_interval: runtime_lane;
  process_cpu?: system_metric;
  process_memory_mb?: system_metric;
  ram?: system_metric;
  refresh_hz: number;
  render: runtime_lane;
  roblox_cpu?: system_metric;
  roblox_fps: number | null;
  system_cpu?: system_metric;
  temperature_c?: system_metric;
  trace_enabled: boolean;
  trace_events_buffered: number;
  updated_at_ms: number;
  viewport_age_ms: number | null;
  world_age_ms: number | null;
};

type subscription = {
  receive: (value: runtime_perf) => void;
  fail: (error: string) => void;
  interval_ms: number;
  visible_only: boolean;
};

type performance_stream = {
  active: boolean;
  subscribers: Set<subscription>;
  unlisten: UnlistenFn | null;
  timer: number | undefined;
  polling: boolean;
  loading: boolean;
  version: number;
  refresh: () => Promise<void>;
  restore: () => void;
};

let __stream: performance_stream | null = null;

function interested(subscriber: subscription) {

  return !subscriber.visible_only || !document.hidden;

}

function schedule_poll(stream: performance_stream) {

  if (stream.timer !== undefined) window.clearInterval(stream.timer);
  stream.timer = undefined;
  if (!stream.active || !stream.polling) return;
  const intervals = [...stream.subscribers].filter(interested).map((subscriber) => subscriber.interval_ms);
  if (!intervals.length) return;
  stream.timer = window.setInterval(() => void stream.refresh(), Math.min(...intervals));

}

function create_stream(): performance_stream {

  const stream: performance_stream = {

    active: true,
    subscribers: new Set(),
    unlisten: null,
    timer: undefined,
    polling: get_runtime_mode() !== "native",
    loading: false,
    version: 0,
    refresh: async () => {

      if (!stream.active || stream.loading || ![...stream.subscribers].some(interested)) return;
      stream.loading = true;
      const version = stream.version;
      try {
        const value = await invoke_backend<runtime_perf>("get_runtime_performance");
        if (stream.active && version === stream.version) deliver(value);
      } catch (error) {
        if (stream.active && version === stream.version) {
          const message = error instanceof Error ? error.message : String(error);
          for (const subscriber of stream.subscribers) if (interested(subscriber)) subscriber.fail(message);
        }
      } finally {
        stream.loading = false;
      }

    },
    restore: () => {

      schedule_poll(stream);
      if (!document.hidden) void stream.refresh();

    }

  };

  function deliver(value: runtime_perf) {

    stream.version += 1;
    for (const subscriber of stream.subscribers) if (interested(subscriber)) subscriber.receive(value);

  }

  if (!stream.polling) {
    void listen<runtime_perf>("app://runtime-performance", ({ payload }) => {

      if (stream.active) deliver(payload);

    })
      .then((stop) => {

        if (stream.active) stream.unlisten = stop;
        else stop();

      })
      .catch(() => {

        stream.polling = true;
        schedule_poll(stream);

      });
  }
  document.addEventListener("visibilitychange", stream.restore);
  return stream;

}

/**begin runtime performance subscription */
export function subscribe_runtime_performance(
  receive: subscription["receive"],
  fail: subscription["fail"],
  interval_ms = 1_000,
  visible_only = false
) {

  if (get_runtime_mode() === "template") return () => undefined;
  const stream     = __stream ?? (__stream = create_stream());
  const subscriber = { receive, fail, interval_ms, visible_only };
  stream.subscribers.add(subscriber);
  schedule_poll(stream);
  void stream.refresh();

  return () => {

    stream.subscribers.delete(subscriber);
    if (stream.subscribers.size) {
      schedule_poll(stream);
      return;
    }
    stream.active = false;
    if (stream.timer !== undefined) window.clearInterval(stream.timer);
    stream.unlisten?.();
    document.removeEventListener("visibilitychange", stream.restore);
    if (__stream === stream) __stream = null;

  };

}

/**begin runtime performance */
export function use_runtime_performance() {

  const [state, set_state] = useState<runtime_perf | null>(null);
  const [error, set_error] = useState<string | null>(null);
  useEffect(
    () =>
      subscribe_runtime_performance((value) => {

        set_state(value);
        set_error(null);

      }, set_error),
    []
  );
  return { error, state };

}
