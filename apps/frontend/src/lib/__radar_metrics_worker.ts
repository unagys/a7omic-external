export {};

type samples = {
  epoch: number;
  observed_for_ms: number;
  refresh_hz: number | null;
  intervals: number[];
  renders: number[];
  requests: number[];
  maintenance: number[];
  ages: number[];
  stale_frames: number;
  dropped_frames: number;
};

type worker_host = {
  onmessage: ((event: MessageEvent<samples>) => void) | null;
  postMessage: (value: unknown) => void;
};

const __host = globalThis as unknown as worker_host;

function percentile(sorted: readonly number[], fraction: number): number {

  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * fraction))] ?? 0;

}

__host.onmessage = ({ data }) => {

  for (const values of [data.intervals, data.renders, data.requests, data.maintenance, data.ages])
    values.sort((a, b) => a - b);

  const present_fps    = (data.intervals.length * 1000) / data.observed_for_ms;
  const present_p50_us = percentile(data.intervals, 0.5);
  const present_p95_us = percentile(data.intervals, 0.95);
  const control_p95_us = percentile(data.requests, 0.95);

  __host.postMessage({
    epoch: data.epoch,
    metrics: {
      observed_for_ms: data.observed_for_ms,
      refresh_hz: data.refresh_hz,
      raf_fps: present_fps,
      interval_p50_us: present_p50_us,
      interval_p95_us: present_p95_us,
      render_p95_us: percentile(data.renders, 0.95),
      request_p95_us: control_p95_us,
      present_fps,
      present_p50_us,
      present_p95_us,
      control_p95_us,
      maintenance_p95_us: percentile(data.maintenance, 0.95),
      snapshot_age_p95_ms: percentile(data.ages, 0.95),
      stale_frames: data.stale_frames,
      dropped_frames: data.dropped_frames
    }
  });

};
