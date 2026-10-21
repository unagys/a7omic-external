import { useEffect, useRef, useState, type PointerEvent } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { __radar_surface_controls as RadarSurfaceControls } from "../../components/controls/__radar_surface_controls";
import { invoke_backend, invoke_backend_buffer } from "../../lib/bridge/__bridge";
import { draw_radar, type radar_bitmap, type radar_resources } from "../../lib/__radar_canvas";
import { load_radar_icons } from "../../lib/__radar_resources";
import type { map_job } from "../../lib/__radar_worker";
import {
  __radar_defaults,
  frame_fresh,
  map_fresh,
  parse_radar_packet,
  type radar_actor,
  type radar_map,
  type radar_packet,
  type vd_radar_settings
} from "../../lib/__vd_radar";

type map_meta = {
  settings: vd_radar_settings;
};

type worker_reply = {
  geometry?: radar_map;
  epoch: number;
  resolution: number;
  bitmap?: ImageBitmap;
  explore?: ImageBitmap;
  explore_bounds?: [number, number, number, number];
  explore_error?: string;
  error?: string;
};
type page_map_job = map_job & { floor_y: number | null };

const __frame_decoder = new TextDecoder();

/**begin live radar window */
export function __universal_radar_page() {

  const canvas             = useRef<HTMLCanvasElement>(null);
  const message            = useRef<HTMLParagraphElement>(null);
  const latest             = useRef<radar_packet | null>(null);
  const presented          = useRef<radar_packet | null>(null);
  const bitmap             = useRef<radar_bitmap | null>(null);
  const action_pending     = useRef(false);
  const action_queue       = useRef<Partial<vd_radar_settings>>({});
  const action_version     = useRef(0);
  const [size, set_size]   = useState({ width: 192, height: 280 });
  const [meta, set_meta]   = useState<map_meta>({ settings: __radar_defaults });
  const [error, set_error] = useState<string | null>(null);

  useEffect(() => {

    let active                           = true;
    let animation                        = 0;
    let frame_pending                    = false;
    let geometry_pending                 = false;
    let worker_pending                   = false;
    let next_job: page_map_job | null    = null;
    let running_job: page_map_job | null = null;
    let failed_job:
      (Pick<page_map_job, "epoch" | "revision" | "floor_y"> & { retry_at: number; attempts: number }) | null = null;
    let geometry_cache: radar_map | null                                                                     = null;
    let pending_bitmap: radar_bitmap | null                                                                  = null;
    let signature                                                                                            = "";
    let last_error                                                                                           = "";
    let map_error                                                                                            = "";
    let motion_previous: radar_packet | null                                                                 = null;
    let metrics_start                                                                                        = performance.now();
    let previous_frame                                                                                       = 0;
    let observed_hz: number | null                                                                           = null;
    let observed_epoch                                                                                       = 0;
    const intervals: number[]                                                                                = [];
    const renders: number[]                                                                                  = [];
    const ages: number[]                                                                                     = [];
    const requests: number[]                                                                                 = [];
    const maintenance: number[]                                                                              = [];
    let stale_frames                                                                                         = 0;
    let dropped_frames                                                                                       = 0;
    let worker: Worker | null                                                                                = null;
    let running_job_started                                                                                  = 0;
    let running_job_timeout                                                                                  = 0;
    let metrics_worker: Worker | null                                                                        = null;
    let metrics_pending                                                                                      = false;
    const resources: radar_resources                                                                         = { icons: {}, avatars: new Map<string, ImageBitmap>() };
    const avatar_attempts                                                                                    = new Map<string, number>();
    const avatar_pending                                                                                     = new Set<string>();
    void load_radar_icons().then((icons) => {

      if (active) resources.icons = icons;

    });
    try {
      metrics_worker = new Worker(new URL("../../lib/__radar_metrics_worker.ts", import.meta.url), { type: "module" });
      metrics_worker.onmessage = ({
        data
      }: MessageEvent<{ epoch: number; metrics: { refresh_hz: number | null } }>) => {

        metrics_pending = false;
        if (
          active &&
          document.visibilityState === "visible" &&
          data.epoch === observed_epoch &&
          data.metrics.refresh_hz === observed_hz
        ) {
          void invoke_backend("report_vd_radar_metrics", { metrics: data.metrics }).catch(() => {});
        }

      };
      metrics_worker.onerror = () => {

        metrics_pending = false;
        metrics_worker?.terminate();
        metrics_worker = null;
        console.warn("Radar metrics worker stopped");

      };
    } catch (reason) {
      console.warn("Radar metrics are unavailable", reason);
    }

    function fail(reason: unknown) {

      if (!active) return;
      const text = reason instanceof Error ? reason.message : String(reason);
      if (text !== last_error) {
        last_error = text;
        set_error(text);
      }

    }

    function meta_changed(packet: radar_packet) {

      const next           = { settings: packet.settings };
      const next_signature = JSON.stringify(next);
      if (next_signature !== signature) {
        signature = next_signature;
        set_meta(next);
      }

    }

    function fetch_avatar(actor: radar_actor | null, now: number) {

      const user_id = actor?.user_id ?? "";
      if (
        !/^[0-9]{1,20}$/.test(user_id) ||
        resources.avatars.has(user_id) ||
        avatar_pending.has(user_id) ||
        avatar_pending.size >= 4 ||
        now < (avatar_attempts.get(user_id) ?? 0)
      )
        return;

      avatar_pending.add(user_id);
      void invoke_backend_buffer("get_vd_radar_avatar", { userId: user_id })
        .then(async (buffer) => {

          if (buffer.byteLength < 8) return;
          const header = new DataView(buffer, 0, 8);
          const width  = header.getUint32(0, true);
          const height = header.getUint32(4, true);
          if (!width || !height || width > 256 || height > 256 || buffer.byteLength !== 8 + width * height * 4) return;
          const pixels = new Uint8ClampedArray(buffer, 8);
          const avatar = await createImageBitmap(new ImageData(pixels, width, height));
          if (!active) {
            avatar.close();
            return;
          }
          resources.avatars.get(user_id)?.close();
          resources.avatars.set(user_id, avatar);

        })
        .catch(() => {})
        .finally(() => {

          avatar_pending.delete(user_id);
          if (!resources.avatars.has(user_id)) avatar_attempts.set(user_id, performance.now() + 2_000);

        });

    }

    function fetch_avatars(packet: radar_packet) {

      const now = performance.now();
      fetch_avatar(packet.frame.local, now);
      for (const actor of packet.frame.actors) fetch_avatar(actor, now);

    }

    function send_job() {

      if (!active || worker_pending || !next_job) return;
      if (retry_blocked(next_job.epoch, next_job.revision, next_job.floor_y)) {
        next_job = null;
        return;
      }
      worker_pending = true;
      running_job = next_job;
      next_job = null;
      running_job_started = performance.now();
      const payload_bytes = running_job.buffer?.byteLength ?? 0;
      running_job_timeout = Math.min(
        60_000,
        15_000 + (payload_bytes / 262_144) * 1_000 + (running_job.explore ? 15_000 : 0)
      );
      try {
        worker ??= create_worker();
        worker.postMessage(running_job, running_job.buffer ? [running_job.buffer] : []);
      } catch (reason) {
        fail_map(reason);
      }

    }

    function create_worker() {

      const current = new Worker(new URL("../../lib/__radar_worker.ts", import.meta.url), { type: "module" });
      current.onmessage = (event: MessageEvent<worker_reply>) => {

        if (current !== worker || !active) {
          event.data.bitmap?.close();
          event.data.explore?.close();
          return;
        }
        receive_map(event);

      };
      current.onerror = (event) => {

        if (current === worker && active) fail_map(event.message || "Map drawing worker stopped");

      };
      current.onmessageerror = () => {

        if (current === worker && active) fail_map("Map worker reply could not be decoded");

      };
      return current;

    }

    function fail_map(reason: unknown) {

      const job = running_job;
      if (job) {
        const attempts = retry_matches(job.epoch, job.revision, job.floor_y) ? failed_job!.attempts + 1 : 1;
        failed_job = {
          epoch: job.epoch,
          revision: job.revision,
          floor_y: job.floor_y,
          attempts,
          retry_at: performance.now() + Math.min(5000, 250 * 2 ** Math.min(attempts - 1, 5))
        };
      }
      running_job = null;
      running_job_started = 0;
      running_job_timeout = 0;
      worker_pending = false;
      worker?.terminate();
      worker = null;
      geometry_cache = null;
      map_error = reason instanceof Error ? reason.message : String(reason);
      fail(map_error);
      send_job();

    }

    function retry_matches(epoch: number, revision: number, floor_y: number | null) {

      return failed_job?.epoch === epoch && failed_job.revision === revision && failed_job.floor_y === floor_y;

    }

    function retry_blocked(epoch: number, revision: number, floor_y: number | null) {

      return retry_matches(epoch, revision, floor_y) && performance.now() < failed_job!.retry_at;

    }

    function prepare_map(revision: number, epoch: number, floor_y: number | null, buffer?: ArrayBuffer) {

      const element = canvas.current;
      if (!active || !element) return;
      if (retry_blocked(epoch, revision, floor_y)) return;
      const resolution = Math.round(
        Math.max(
          512,
          Math.min(3072, Math.max(element.clientWidth, element.clientHeight) * (window.devicePixelRatio || 1) * 3)
        )
      );
      const scale      =
        Math.min(element.clientWidth, element.clientHeight) /
        (2 * (latest.current?.settings.range ?? __radar_defaults.range));
      if (!buffer && (worker_pending || next_job)) return;
      next_job = {
        ...(buffer ? { buffer } : {}),
        revision,
        epoch,
        floor_y,
        resolution,
        scale,
        explore: latest.current?.settings.view === "explore"
      };
      send_job();

    }

    function advance_map(packet: radar_packet, now: number) {

      const candidate = pending_bitmap;
      if (!candidate) return;
      const frame = packet.frame;
      if (candidate.epoch !== frame.epoch) {
        if (geometry_cache === candidate.geometry) geometry_cache = null;
        candidate.image.close();
        candidate.explore?.close();
        pending_bitmap = null;
        return;
      }
      if (bitmap.current?.epoch === candidate.epoch && bitmap.current.geometry.revision > candidate.geometry.revision) {
        if (geometry_cache === candidate.geometry) geometry_cache = null;
        candidate.image.close();
        candidate.explore?.close();
        pending_bitmap = null;
        return;
      }
      if (map_fresh(frame, candidate.geometry, now)) {
        bitmap.current?.image.close();
        bitmap.current?.explore?.close();
        bitmap.current = candidate;
        pending_bitmap = null;
        return;
      }
      const same_floor = frame.floor_y !== null && Math.abs(candidate.geometry.floor_y - frame.floor_y) <= 0.01;
      const old_source = now >= candidate.geometry.sampled_at_ms && now - candidate.geometry.sampled_at_ms > 2_000;
      const obsolete   =
        frame_fresh(frame, now) &&
        frame.geometry_revision >= candidate.geometry.revision &&
        (!same_floor || (frame.geometry_revision > candidate.geometry.revision && old_source));
      if (obsolete) {
        if (geometry_cache === candidate.geometry) geometry_cache = null;
        candidate.image.close();
        candidate.explore?.close();
        pending_bitmap = null;
      }

    }

    function receive_map(event: MessageEvent<worker_reply>) {

      const result = event.data;
      const job    = running_job;
      if (result.error) {
        fail_map(result.error);
        return;
      }
      worker_pending = false;
      running_job = null;
      if (job && running_job_started) maintenance.push((performance.now() - running_job_started) * 1000);
      running_job_started = 0;
      running_job_timeout = 0;
      const frame = latest.current?.frame;
      // keep a completed newer slice until frame IPC catches up; drawing still checks freshness.
      if (
        active &&
        result.bitmap &&
        result.geometry &&
        job &&
        frame?.epoch === result.epoch &&
        result.epoch === job.epoch &&
        result.geometry.epoch === job.epoch &&
        result.geometry.revision >= job.revision
      ) {
        map_error = "";
        failed_job = null;
        const candidate = {

          image: result.bitmap,
          explore: result.explore,
          explore_bounds: result.explore_bounds,
          explore_error: result.explore_error,
          geometry: result.geometry,
          epoch: result.epoch,
          resolution: result.resolution

        };
        const current_revision = bitmap.current?.epoch === result.epoch ? bitmap.current.geometry.revision : 0;
        if (
          result.geometry.revision >= current_revision &&
          (!pending_bitmap || result.geometry.revision >= pending_bitmap.geometry.revision)
        ) {
          geometry_cache = result.geometry;
          pending_bitmap?.image.close();
          pending_bitmap?.explore?.close();
          pending_bitmap = candidate;
          advance_map(latest.current!, Date.now());
        } else {
          result.bitmap.close();
          result.explore?.close();
          geometry_cache = null;
        }
        if (latest.current) meta_changed(latest.current);
      } else {
        result.bitmap?.close();
        result.explore?.close();
      }
      send_job();

    }

    function fetch_geometry(packet: radar_packet) {

      const revision             = packet.frame.geometry_revision;
      const floor_y              = packet.frame.floor_y;
      const needs_explore_source =
        packet.settings.view === "explore" && !!bitmap.current && !bitmap.current.explore && !worker;
      const cached               = [geometry_cache, pending_bitmap?.geometry, bitmap.current?.geometry].some(
        (geometry) =>
          geometry?.epoch === packet.frame.epoch &&
          (geometry.revision > revision ||
            (geometry.revision === revision && floor_y !== null && Math.abs(geometry.floor_y - floor_y) <= 0.01))
      );
      if (
        !revision ||
        geometry_pending ||
        (cached && !needs_explore_source) ||
        retry_blocked(packet.frame.epoch, revision, floor_y) ||
        (running_job?.epoch === packet.frame.epoch && running_job.revision === revision) ||
        (next_job?.epoch === packet.frame.epoch && next_job.revision === revision)
      )
        return;
      geometry_pending = true;
      const epoch = packet.frame.epoch;
      void invoke_backend_buffer("get_vd_radar_map", { revision })
        .then((buffer) => {

          if (!active || latest.current?.frame.epoch !== epoch) return;
          prepare_map(revision, epoch, floor_y, buffer);

        })
        .catch(fail)
        .finally(() => {

          geometry_pending = false;

        });

    }

    function fetch_frame() {

      if (frame_pending || !active) return;
      frame_pending = true;
      const version        = action_version.current;
      const after_sequence = latest.current?.frame.sequence ?? 0;
      void invoke_backend_buffer("get_vd_radar_frame_bytes", { afterSequence: after_sequence })
        .then((buffer) => {

          if (!active) return;
          const started = performance.now();
          const value   = JSON.parse(__frame_decoder.decode(buffer)) as unknown;
          const packet  = parse_radar_packet(value);
          if (!packet) throw new Error("Radar frame payload is invalid");
          if (latest.current && (action_pending.current || version !== action_version.current))
            packet.settings = latest.current.settings;
          const current  = bitmap.current;
          const reusable =
            !!current &&
            !!packet.frame.geometry_cache_key &&
            current.geometry.cache_key === packet.frame.geometry_cache_key &&
            current.geometry.map_key === packet.frame.map_key;
          if (current && reusable) {
            current.epoch = packet.frame.epoch;
            current.geometry = {
              ...current.geometry,
              epoch: packet.frame.epoch,
              revision: packet.frame.geometry_revision,
              floor_y: packet.frame.floor_y ?? current.geometry.floor_y,
              cached: packet.frame.geometry_cached
            };
            geometry_cache = current.geometry;
          }
          if (latest.current?.frame.epoch !== packet.frame.epoch) {
            worker?.terminate();
            worker = null;
            worker_pending = false;
            running_job = null;
            running_job_started = 0;
            running_job_timeout = 0;
            failed_job = null;
            map_error = "";
            geometry_cache = null;
            next_job = null;
            pending_bitmap?.image.close();
            pending_bitmap?.explore?.close();
            pending_bitmap = null;
            if (current && reusable) geometry_cache = current.geometry;
            else if (current && packet.frame.map_key && current.geometry.map_key !== packet.frame.map_key) {
              current.image.close();
              current.explore?.close();
              bitmap.current = null;
            }
            if (presented.current?.frame.epoch !== packet.frame.epoch) {
              presented.current = null;
              motion_previous = null;
            }
          }
          latest.current = packet;
          if (frame_fresh(packet.frame, Date.now())) {
            const previous = presented.current;
            const fallback = motion_previous;
            motion_previous =
              previous?.frame.epoch === packet.frame.epoch &&
              previous.frame.local?.id === packet.frame.local?.id &&
              previous.frame.local?.generation === packet.frame.local?.generation &&
              previous.frame.sampled_at_ms < packet.frame.sampled_at_ms
                ? previous
                : fallback?.frame.epoch === packet.frame.epoch &&
                    fallback.frame.local?.id === packet.frame.local?.id &&
                    fallback.frame.local?.generation === packet.frame.local?.generation &&
                    fallback.frame.sampled_at_ms < packet.frame.sampled_at_ms
                  ? fallback
                  : null;
            presented.current = packet;
          }
          fetch_avatars(packet);
          advance_map(packet, Date.now());
          meta_changed(packet);
          if (packet.window.error) fail(packet.window.error);
          else if (last_error && !map_error) {
            last_error = "";
            set_error(null);
          }
          fetch_geometry(packet);
          requests.push((performance.now() - started) * 1000);
          if (requests.length > 16384) requests.length = 0;

        })
        .catch(fail)
        .finally(() => {

          frame_pending = false;

        });

    }

    function tick(timestamp: number) {

      if (!active) return;
      // recover a silent worker failure without throttling presentation.
      if (worker_pending && performance.now() - running_job_started > running_job_timeout)
        fail_map("Map drawing worker timed out");
      const element    = canvas.current;
      const started    = performance.now();
      const now        = Date.now();
      const source     = latest.current;
      const retained   = presented.current;
      const can_retain =
        !!retained &&
        frame_fresh(retained.frame, now) &&
        (!source?.frame.epoch || source.frame.epoch === retained.frame.epoch) &&
        (!source?.frame.map_key || !retained.frame.map_key || source.frame.map_key === retained.frame.map_key);
      const packet     =
        source && frame_fresh(source.frame, now)
          ? source
          : can_retain
            ? source
              ? {
                  ...retained,
                  settings: source.settings,
                  window: source.window,
                  refresh_hz: source.refresh_hz,
                  metrics: source.metrics
                }
              : retained
            : source;
      if (source) advance_map(source, now);
      if (
        source?.settings.view === "explore" &&
        bitmap.current &&
        !bitmap.current.explore &&
        worker &&
        !worker_pending &&
        !next_job &&
        !retry_blocked(source.frame.epoch, source.frame.geometry_revision, source.frame.floor_y)
      ) {
        prepare_map(source.frame.geometry_revision, source.frame.epoch, source.frame.floor_y);
      }
      if (element) draw_radar(element, packet, bitmap.current, now, resources, motion_previous);
      const valid      = !!packet && frame_fresh(packet.frame, now);
      const mesh_ready =
        packet?.settings.view !== "explore" || (!!bitmap.current?.explore && !!bitmap.current.explore_bounds);
      const map_ready  =
        valid &&
        mesh_ready &&
        !!bitmap.current &&
        bitmap.current.epoch === packet.frame.epoch &&
        map_fresh(packet.frame, bitmap.current.geometry, now);
      if (message.current) {
        const geometry_available =
          packet?.frame.geometry_age_ms !== null &&
          packet?.frame.geometry_age_ms !== undefined &&
          packet.frame.geometry_age_ms <= 2_000;
        const text               = !valid
          ? "Waiting for players"
          : !map_ready
            ? "Live markers"
            : packet.settings.view === "chase" && bitmap.current?.geometry.wall_count === 0
              ? "No walls observed"
              : bitmap.current?.geometry.partial || bitmap.current?.geometry.truncated
                ? "Partial map"
                : "";
        const detail             = !valid
          ? "A fresh local player snapshot is unavailable. Stale positions are hidden."
          : packet.frame.geometry_cached
            ? "The matching cached map is shown while current geometry refreshes."
            : !geometry_available
              ? "Live markers are available. Current map geometry is not available."
              : packet.frame.floor_y === null
                ? "Live markers are available. No floor geometry is observed here."
                : !mesh_ready && bitmap.current?.explore_error
                  ? `3D geometry is unavailable: ${bitmap.current.explore_error}`
                  : !map_ready
                    ? "Live markers are available. The matching floor map is being prepared."
                    : bitmap.current?.geometry.truncated
                      ? "The map source reached its geometry limit. Coverage is incomplete."
                      : "Only observed geometry is shown. Missing walls are not inferred.";
        if (message.current.title !== detail) message.current.title = detail;
        message.current.hidden = !text;
        const state = map_ready ? "ready" : "waiting";
        if (message.current.dataset.state !== state) message.current.dataset.state = state;
        if (message.current.textContent !== text) message.current.textContent = text;
      }
      if (document.visibilityState === "visible") {
        if (packet?.refresh_hz !== observed_hz || (packet.frame.epoch > 0 && packet.frame.epoch !== observed_epoch)) {
          observed_hz = packet?.refresh_hz ?? null;
          observed_epoch = packet?.frame.epoch ?? 0;
          metrics_start = timestamp;
          intervals.length = 0;
          renders.length = 0;
          ages.length = 0;
          requests.length = 0;
          maintenance.length = 0;
          previous_frame = 0;
          stale_frames = 0;
          dropped_frames = 0;
        }
        if (previous_frame) {
          const delta = timestamp - previous_frame;
          intervals.push(delta * 1000);
          if (observed_hz && delta > (1.5 * 1000) / observed_hz)
            dropped_frames += Math.max(0, Math.round(delta / (1000 / observed_hz)) - 1);
        }
        previous_frame = timestamp;
        renders.push((performance.now() - started) * 1000);
        if (valid) ages.push(now - packet.frame.sampled_at_ms);
        else stale_frames++;
        if (timestamp - metrics_start >= 10_000 && intervals.length) {
          const duration = timestamp - metrics_start;
          if (metrics_worker && !metrics_pending) {
            metrics_pending = true;
            metrics_worker.postMessage({
              epoch: observed_epoch,
              observed_for_ms: duration,
              refresh_hz: observed_hz,
              intervals,
              renders,
              requests,
              ages,
              maintenance,
              stale_frames,
              dropped_frames
            });
          }
          metrics_start = timestamp;
          intervals.length = 0;
          renders.length = 0;
          ages.length = 0;
          requests.length = 0;
          maintenance.length = 0;
          stale_frames = 0;
          dropped_frames = 0;
        }
      } else {
        previous_frame = 0;
        metrics_start = timestamp;
        intervals.length = 0;
        renders.length = 0;
        ages.length = 0;
        requests.length = 0;
        maintenance.length = 0;
        stale_frames = 0;
        dropped_frames = 0;
      }
      fetch_frame();
      animation = requestAnimationFrame(tick);

    }

    const resize = new ResizeObserver(() => {

      if (canvas.current) set_size({ width: canvas.current.clientWidth, height: canvas.current.clientHeight });
      const packet = latest.current;
      if (geometry_cache && packet?.frame.geometry_revision === geometry_cache.revision)
        prepare_map(geometry_cache.revision, packet.frame.epoch, packet.frame.floor_y);

    });
    if (canvas.current) resize.observe(canvas.current);
    fetch_frame();
    animation = requestAnimationFrame(tick);
    return () => {

      active = false;
      cancelAnimationFrame(animation);
      resize.disconnect();
      worker?.terminate();
      metrics_worker?.terminate();
      bitmap.current?.image.close();
      bitmap.current?.explore?.close();
      bitmap.current = null;
      latest.current = null;
      presented.current = null;
      pending_bitmap?.image.close();
      pending_bitmap?.explore?.close();
      pending_bitmap = null;
      for (const avatar of resources.avatars.values()) avatar.close();
      resources.avatars.clear();

    };

  }, []);

  function update(patch: Partial<vd_radar_settings>) {

    action_version.current++;
    action_queue.current = { ...action_queue.current, ...patch };
    if (latest.current) latest.current = { ...latest.current, settings: { ...latest.current.settings, ...patch } };
    set_meta((current) => ({ ...current, settings: { ...current.settings, ...patch } }));
    flush_changes();

  }

  function flush_changes() {

    if (action_pending.current || !Object.keys(action_queue.current).length) return;
    action_pending.current = true;
    const patch = action_queue.current;
    action_queue.current = {};
    void invoke_backend("update_settings", { patch: { universal: { radar: patch } } })
      .catch((reason: unknown) => set_error(reason instanceof Error ? reason.message : String(reason)))
      .finally(() => {

        action_pending.current = false;
        flush_changes();

      });

  }

  function drag(event: PointerEvent<HTMLElement>) {

    if (meta.settings.locked || event.button !== 0 || (event.target as Element).closest("button, [role=button]"))
      return;
    void getCurrentWindow()
      .startDragging()
      .catch((reason: unknown) => set_error(String(reason)));

  }

  const locked = meta.settings.locked;

  return (

    <main
      className     = {`relative size-full select-none overflow-hidden bg-transparent text-[#dededc] ${locked ? "" : "cursor-move"}`}
      aria-label    = "Violence District minimap"
      onPointerDown = {drag}
    >
      <canvas
        key        = "minimap"
        ref        = {canvas}
        className  = "ml-[44px] block h-full w-[calc(100%-88px)]"
        aria-label = "Observed map and current player positions"
      />
      <p
        ref       = {message}
        className = "pointer-events-none absolute left-1/2 top-[73%] -translate-x-1/2 whitespace-nowrap rounded bg-settings-full px-2 py-0.5 text-center text-[10px] leading-4 text-[#a4b0b1]"
      >
        Waiting for players</p>
      {error && (
        <p
          role      = "alert"
          title     = {error}
          className = "pointer-events-none absolute inset-x-10 top-[36%] text-center text-[10px] text-[#c3a9a1]"
        >
          Map unavailable</p>
      )}
      <RadarSurfaceControls
        canvas_height = {size.height}
        canvas_width  = {size.width}
        on_change     = {update}
        settings      = {meta.settings}
      />
    </main>

  );

}
