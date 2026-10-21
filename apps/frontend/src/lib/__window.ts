import { invoke } from "@tauri-apps/api/core";
import { useLayoutEffect, useState, type RefObject } from "react";

export type window_mode = "auth_checking" | "bootstrap" | "login" | "waiting";
export type hit_region = {
  height: number;
  width: number;
  x: number;
  y: number;
};
export type frame_fit = {
  height: number;
  scale: number;
  width: number;
};

function is_native_host() {

  return "__TAURI_INTERNALS__" in window;

}

function clamp_size(value: number) {

  if (!Number.isFinite(value)) return 1;

  return Math.max(1, Math.ceil(value));

}

/**begin get_frame_fit */
export function get_frame_fit(
  frame_width: number,
  frame_height: number,
  viewport_width: number,
  viewport_height: number,
  safe_gap = 12
): frame_fit {

  const __frame_width      = clamp_size(frame_width);
  const __frame_height     = clamp_size(frame_height);
  const __viewport_width   = clamp_size(viewport_width);
  const __viewport_height  = clamp_size(viewport_height);
  const __safe_gap         = Number.isFinite(safe_gap) ? Math.max(0, safe_gap) : 0;
  const __available_width  = Math.max(1, __viewport_width - __safe_gap * 2);
  const __available_height = Math.max(1, __viewport_height - __safe_gap * 2);
  const __scale            = Math.min(1, __available_width / __frame_width, __available_height / __frame_height);

  return {
    height: Math.ceil(__frame_height * __scale),
    scale: __scale,
    width: Math.ceil(__frame_width * __scale)
  };

}

/**begin use_frame_fit */
export function use_frame_fit(frame_width: number, frame_height: number, safe_gap = 12) {

  const [fit, set_fit] = useState(() =>
    get_frame_fit(frame_width, frame_height, window.innerWidth, window.innerHeight, safe_gap)
  );

  useLayoutEffect(() => {

    function sync_fit() {

      const __next = get_frame_fit(frame_width, frame_height, window.innerWidth, window.innerHeight, safe_gap);

      set_fit((current) =>
        current.width === __next.width && current.height === __next.height && current.scale === __next.scale
          ? current
          : __next
      );

    }

    window.addEventListener("resize", sync_fit);
    sync_fit();

    return () => window.removeEventListener("resize", sync_fit);

  }, [frame_height, frame_width, safe_gap]);

  return fit;

}

/**begin fit_window */
export async function fit_window(width: number, height: number, mode: window_mode, padding = 0) {

  if (!is_native_host()) return;

  const __width  = clamp_size(width + padding * 2);
  const __height = clamp_size(height + padding * 2);

  await invoke("sync_v2_window", { height: __height, mode, width: __width });

}

/**begin get hit regions */
export function get_hit_regions(root: ParentNode = document): hit_region[] {

  return read_hit_regions(root.querySelectorAll<HTMLElement>("[data-v2-frame]"));

}

function read_hit_regions(nodes: Iterable<HTMLElement>): hit_region[] {

  return Array.from(nodes).flatMap((node) => {

    const __style   = window.getComputedStyle(node);
    const __opacity = Number.parseFloat(__style.opacity);
    const __rect    = node.getBoundingClientRect();

    if (
      node.closest("[aria-hidden='true']") ||
      __style.display === "none" ||
      __style.visibility === "hidden" ||
      (Number.isFinite(__opacity) && __opacity <= 0.01) ||
      __rect.width <= 0 ||
      __rect.height <= 0
    )
      return [];

    return [
      {
        height: __rect.height,
        width: __rect.width,
        x: __rect.x,
        y: __rect.y
      }
    ];

  });

}

/**begin use hit regions */
export function use_hit_regions() {

  useLayoutEffect(() => {

    if (!is_native_host()) return;

    let __active                       = true;
    let __frame: number | null         = null;
    let __last_signature               = "";
    let __pending: hit_region[] | null = null;
    let __sending                      = false;
    let __refresh_frames               = true;
    let __frames                       = new Set<HTMLElement>();

    async function send_regions() {

      if (__sending) return;
      __sending = true;

      while (__active && __pending !== null) {
        const __regions = __pending;

        __pending = null;
        await invoke("sync_v2_hit_regions", { regions: __regions }).catch(() => undefined);
      }

      __sending = false;

    }

    function sync_regions() {

      __frame = null;
      if (!__active) return;
      if (__refresh_frames) {
        __refresh_frames = false;
        const __next = new Set(document.querySelectorAll<HTMLElement>("[data-v2-frame]"));

        for (const node of __frames) {
          if (!__next.has(node)) __resize.unobserve(node);
        }
        for (const node of __next) {
          if (!__frames.has(node)) __resize.observe(node);
        }
        __frames = __next;
      }

      const __regions   = read_hit_regions(__frames);
      const __signature = JSON.stringify(__regions);

      if (__signature === __last_signature) return;

      __last_signature = __signature;
      __pending = __regions;
      void send_regions();

    }

    function queue_regions() {

      if (__frame !== null) return;
      __frame = window.requestAnimationFrame(sync_regions);

    }

    const __resize = new ResizeObserver(queue_regions);

    const __previous_style = document.createElement("span").style;

    function changes_bounds(record: MutationRecord) {

      const __target = record.target;

      if (record.type !== "attributes" || record.attributeName !== "style" || !(__target instanceof HTMLElement))
        return true;
      for (const frame of __frames) {
        if (__target === frame || __target.contains(frame)) return true;
      }

      __previous_style.cssText = record.oldValue ?? "";
      const __next_style = __target.style;

      for (const style of [__previous_style, __next_style]) {
        for (let index = 0; index < style.length; index += 1) {
          const __property = style.item(index);

          if (__property === "opacity" || __property === "transform") continue;
          if (
            __previous_style.getPropertyValue(__property) !== __next_style.getPropertyValue(__property) ||
            __previous_style.getPropertyPriority(__property) !== __next_style.getPropertyPriority(__property)
          )
            return true;
        }
      }

      return false;

    }

    function observe_frames(records: MutationRecord[]) {

      if (records.some((record) => record.type === "childList" || record.attributeName === "data-v2-frame")) {
        __refresh_frames = true;
      }
      if (__refresh_frames || records.some(changes_bounds)) queue_regions();

    }

    const __mutations = new MutationObserver(observe_frames);

    __mutations.observe(document.documentElement, {
      attributeFilter: ["aria-hidden", "class", "data-v2-frame", "hidden", "style"],
      attributes: true,
      attributeOldValue: true,
      childList: true,
      subtree: true
    });
    window.addEventListener("resize", queue_regions);
    queue_regions();

    return () => {

      __active = false;
      __mutations.disconnect();
      __resize.disconnect();
      window.removeEventListener("resize", queue_regions);
      if (__frame !== null) window.cancelAnimationFrame(__frame);

    };

  }, []);

}

/**begin use_auto_size */
export function use_auto_size(ref: RefObject<HTMLElement | null>, mode: window_mode, enabled = true, padding = 0) {

  useLayoutEffect(() => {

    const __node = ref.current;

    if (!enabled || !__node || !is_native_host()) return;

    const __target = __node;

    let __frame: number | null = null;
    let __last_width           = 0;
    let __last_height          = 0;

    function sync_size() {

      __frame = null;
      const __rect   = __target.getBoundingClientRect();
      const __width  = Math.ceil(__rect.width);
      const __height = Math.ceil(__rect.height);

      if (__width < 1 || __height < 1) return;
      if (__width === __last_width && __height === __last_height) return;

      __last_width = __width;
      __last_height = __height;
      void fit_window(__width, __height, mode, padding);

    }

    function queue_size() {

      if (__frame !== null) window.cancelAnimationFrame(__frame);
      __frame = window.requestAnimationFrame(sync_size);

    }

    const __observer = new ResizeObserver(queue_size);

    __observer.observe(__target);
    queue_size();

    return () => {

      __observer.disconnect();
      if (__frame !== null) window.cancelAnimationFrame(__frame);

    };

  }, [enabled, mode, padding, ref]);

}
