import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";

import __mock_avatar from "../../assets/fuckin_mock.av.png";
import { __icon as __Icon } from "../../components/icons/__icon";
import { __esp_draw_frame as __EspDrawFrame, type esp_draw_frame } from "../../components/__esp_draw_frame";
import type { avatar_preview_avatar } from "./__avatar_preview_scene";
import { create_scene, load_scene, type scene_api, type screen_box, type preview_view } from "./__esp_preview_scene";
import { __esp_hud as __EspHud, type esp_preview_settings, type esp_preview_state } from "./__esp_preview_hud";
import { get_icon } from "../../lib/icons/__services";
import { invoke_preview_backend } from "../../lib/bridge/__bridge";

export type { preview_view } from "./__esp_preview_scene";
export type { esp_preview_settings, esp_preview_state } from "./__esp_preview_hud";

type preview_status = "loading" | "ready" | "unavailable";

const __camera_icon = get_icon("camera-1");

/**begin esp preview */
export function __esp_preview({
  controls,
  preview_state = "enemy",
  settings,
  view
}: {
  controls?: ReactNode;
  preview_state?: esp_preview_state;
  settings: esp_preview_settings;
  view?: RefObject<preview_view | null>;
}) {

  const __reduced_motion     = useReducedMotion();
  const __canvas_ref         = useRef<HTMLCanvasElement>(null);
  const __host_ref           = useRef<HTMLDivElement>(null);
  const __scene_ref          = useRef<scene_api | null>(null);
  const __ready_ref          = useRef(false);
  const [avatar, set_avatar] = useState<avatar_preview_avatar | null>(null);
  const [box, set_box]       = useState<screen_box | null>(null);
  const [frame, set_frame]   = useState<esp_draw_frame | null>(null);
  const [status, set_status] = useState<preview_status>("loading");
  const __frame_queue        = useRef<{ running: boolean; pending: (() => Promise<void>) | null }>({
    running: false,
    pending: null
  });
  const __frame_context      = useRef({ active: false, valid: false });

  useEffect(() => {

    const __canvas = __canvas_ref.current;
    const __host   = __host_ref.current;

    if (!__canvas || !__host) return;
    try {
      const __scene = create_scene(__canvas, __host, set_box);

      __scene_ref.current = __scene;
      return () => {

        if (view && __ready_ref.current) view.current = __scene.get_view();
        __ready_ref.current = false;
        __scene.dispose();
        __scene_ref.current = null;

      };
    } catch {
      set_status("unavailable");
      return;
    }

  }, [view]);

  useEffect(() => {

    const __color  =
      preview_state === "target"
        ? (settings.chams_target_fill_color ?? settings.target_color ?? "#FFD166")
        : preview_state === "team"
          ? (settings.chams_team_fill_color ?? settings.team_color ?? "#4E8CFF")
          : (settings.chams_hidden_fill_color ?? settings.not_visible_color ?? "#FF4D5A");
    const __active =
      settings.chams_enabled === true &&
      settings.chams_through_walls !== false &&
      (settings.chams_fill !== false || settings.chams_outline === true);

    __scene_ref.current?.set_chams(
      __active
        ? {
            color: __color,
            fill: settings.chams_fill !== false,
            fill_opacity: settings.chams_fill_opacity ?? 0.82,
            outline: settings.chams_outline === true,
            outline_opacity: settings.chams_outline_opacity ?? 1,
            through_walls: settings.chams_through_walls !== false
          }
        : null
    );

  }, [
    preview_state,
    settings.chams_enabled,
    settings.chams_fill,
    settings.chams_fill_opacity,
    settings.chams_hidden_fill_color,
    settings.chams_outline,
    settings.chams_outline_opacity,
    settings.chams_target_fill_color,
    settings.chams_team_fill_color,
    settings.chams_through_walls,
    settings.not_visible_color,
    settings.target_color,
    settings.team_color
  ]);

  useEffect(() => {

    const context = { active: true, valid: false };

    __frame_context.current = context;
    set_frame(null);
    return () => {

      context.active = false;

    };

  }, [avatar, preview_state, settings]);

  useEffect(() => {

    const __context = __frame_context.current;
    const __queue   = __frame_queue.current;

    if (
      !avatar ||
      !box ||
      box.viewport_width < 1 ||
      box.viewport_height < 1 ||
      ![box.left, box.right, box.top, box.bottom].every(Number.isFinite)
    ) {
      __context.valid = false;
      __queue.pending = null;
      set_frame(null);
      return;
    }
    __context.valid = true;
    const __box = box;

    async function request_frame() {

      if (!__context.active || !__context.valid) return;
      try {
        const next_frame = await invoke_preview_backend<esp_draw_frame>("get_esp_preview_frame", {
          request: {
            height: Math.round(__box.viewport_height),
            max: { x: __box.right, y: __box.bottom },
            min: { x: __box.left, y: __box.top },
            parts: __box.rig.parts,
            settings: {
              ...settings,
              box_type: settings.box_type ?? settings.box_mode ?? "full"
            },
            state: preview_state,
            width: Math.round(__box.viewport_width)
          }
        });

        // camera motion replaces pending work without starving completed frames
        if (
          __context.active &&
          __context.valid &&
          next_frame.width > 0 &&
          next_frame.height > 0 &&
          Array.isArray(next_frame.commands)
        )
          set_frame(next_frame);
      } catch (error) {
        if (__context.active && __context.valid) {
          console.warn("ESP preview renderer is unavailable", error);
          set_frame(null);
        }
      }

    }

    async function drain_frames() {

      if (__queue.running) return;
      __queue.running = true;
      try {
        while (__queue.pending) {
          const request = __queue.pending;

          __queue.pending = null;
          await request();
        }
      } finally {
        __queue.running = false;
      }

    }

    __queue.pending = request_frame;
    void drain_frames();

    return () => {

      if (__queue.pending === request_frame) __queue.pending = null;

    };

  }, [avatar, box, preview_state, settings]);

  useEffect(() => {

    let __active  = true;
    const __abort = new AbortController();

    void load_scene(() => __active, __abort.signal).then((next_scene) => {

      if (!__active) return;
      const __loaded = next_scene
        ? __scene_ref.current?.set_avatar(next_scene.avatar, next_scene.textures) === true
        : false;

      if (!next_scene || !__loaded) {
        set_status("unavailable");
        return;
      }
      if (view?.current) __scene_ref.current?.set_view(view.current);
      __ready_ref.current = true;
      set_avatar(next_scene.avatar);
      set_status("ready");

    });

    return () => {

      __active = false;
      __abort.abort();

    };

  }, [view]);

  const __empty_text = status === "loading" ? "Loading x28bian avatar asset" : "Static avatar asset failed to load";

  return (

    <section
      className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary"
      data-esp-preview
    >
      <header className="flex h-[70px] shrink-0 items-center px-6">
        <div>
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">
            Preview</h2>
        </div>
      </header>

      <div
        className = "relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-settings-secondary"
        ref       = {__host_ref}
      >
        <canvas
          aria-label = "Local 3D avatar preview"
          className  = {`block size-full cursor-grab active:cursor-grabbing ${preview_state === "offscreen" ? "opacity-0" : ""}`}
          ref        = {__canvas_ref}
        />
        {controls ? <div className="absolute top-3 right-12 z-40">{controls}</div> : null}
        {frame ? (
          <__EspDrawFrame avatar={__mock_avatar} frame={frame} opacity={settings.opacity} />
        ) : avatar && box ? (
          <__EspHud avatar={avatar} box={box} preview_state={preview_state} settings={settings} />
        ) : null}
        {status !== "ready" ? (
          <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
            <p className="m-0 max-w-[190px] text-[11px] font-medium leading-5 text-white/40">{__empty_text}</p>
          </div>
        ) : null}
        {status === "ready" ? (
          <motion.button
            aria-label = "Reset preview camera"
            className  = "absolute top-3 right-3 grid size-8 place-items-center rounded-full border border-settings-border bg-settings-primary text-settings-text-secondary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7]"
            onClick    = {() => __scene_ref.current?.reset_camera()}
            type       = "button"
            {...(!__reduced_motion ? { whileTap: { scale: 0.94 } } : {})}
          >
            <__Icon class_name="size-3.5" src={__camera_icon} />
          </motion.button>
        ) : null}
      </div>
    </section>

  );

}
