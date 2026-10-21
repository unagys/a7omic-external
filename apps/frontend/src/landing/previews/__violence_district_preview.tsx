import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { RiCloseLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { __icon as __Icon } from "../../components/icons/__icon";
import { __settings_select as __Select } from "../../components/controls/settings/__controls";
import { get_icon } from "../../lib/icons/__services";
import type { violence_district_settings } from "../../lib/settings/__store";
import { __vd_preview_hud as __VdPreviewHud, preview_opacity, type preview_health } from "./__vd_preview_hud";
import { __player_hud as __PlayerHud, __world_hud as __WorldHud } from "./__vd_preview_overlay";
import {
  __models,
  __model_order,
  __unavailable_models,
  __unavailable_reasons,
  get_preview_model_options,
  get_world_color,
  type preview_model_id
} from "./__vd_preview_models";
import { create_scene, type model_projection, type scene_api } from "./__vd_preview_scene";

export { get_preview_model_options, get_world_label } from "./__vd_preview_models";
export type { preview_model_id } from "./__vd_preview_models";
export type { screen_box } from "./__vd_preview_scene";
export { get_player_hud_style, get_player_pill_width } from "./__vd_preview_overlay";
export type { player_hud_style } from "./__vd_preview_overlay";

const __reset_icon = get_icon("arrow-rotate-counter-clockwise");

function __rolling_text({ value }: { value: string }) {

  const __reduced_motion = useReducedMotion();

  return (

    <span className="grid h-4 overflow-hidden leading-4">
      <AnimatePresence initial={false}>
        <motion.span
          animate    = {{ opacity: 1, y: 0 }}
          className  = "col-start-1 row-start-1"
          exit       = {{ opacity: 0, y: __reduced_motion ? 0 : -8 }}
          initial    = {{ opacity: 0, y: __reduced_motion ? 0 : 8 }}
          key        = {value}
          transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
        >
          {value}
        </motion.span>
      </AnimatePresence>
    </span>

  );

}

/**begin violence district preview */
export function __violence_district_preview({
  controls,
  model_id: selected_model_id,
  on_close,
  settings
}: {
  controls?: ReactNode;
  model_id?: preview_model_id;
  on_close?: (() => void) | undefined;
  settings: violence_district_settings["visuals"];
}) {

  const __RollingText = __rolling_text;

  const __reduced_motion               = useReducedMotion();
  const __canvas_ref                   = useRef<HTMLCanvasElement>(null);
  const __host_ref                     = useRef<HTMLDivElement>(null);
  const __scene_ref                    = useRef<scene_api | null>(null);
  const [local_model_id, set_model_id] = useState<preview_model_id>("survivor");
  const [projection, set_projection]   = useState<model_projection | null>(null);
  const [status, set_status]           = useState<"loading" | "ready" | "unavailable">("loading");
  const [far, set_far]                 = useState(false);
  const [focused, set_focused]         = useState(true);
  const [health, set_health]           = useState<preview_health>("Healthy");
  const [reset_turn, set_reset_turn]   = useState(0);
  const model_id                       = selected_model_id ?? local_model_id;
  const __model                        = __models[model_id];
  const __meters                       = far ? 60 : 18;
  const __detailed                     = settings.esp_preset === "detailed";

  useEffect(() => {

    const __canvas = __canvas_ref.current;
    const __host   = __host_ref.current;

    if (!__canvas || !__host) return;
    try {
      const __scene = create_scene(__canvas, __host, set_projection);

      __scene_ref.current = __scene;
      return () => {

        __scene.dispose();
        __scene_ref.current = null;

      };
    } catch {
      set_status("unavailable");
      return;
    }

  }, []);

  useEffect(() => {

    let __active = true;

    set_status("loading");
    set_projection(null);
    void __scene_ref.current?.set_model(__model).then((loaded) => {

      if (__active) set_status(loaded ? "ready" : "unavailable");

    });
    return () => {

      __active = false;

    };

  }, [__model]);

  useEffect(() => {

    __scene_ref.current?.set_facing_direction(
      status === "ready" && model_id === "killer" && settings.esp && settings.killer_esp && settings.facing_direction,
      settings.esp_opacity / 100
    );

  }, [model_id, settings.esp, settings.esp_opacity, settings.facing_direction, settings.killer_esp, status]);

  useEffect(() => {

    const __outlined = true;

    __scene_ref.current?.set_world_style(
      status === "ready" &&
        __outlined &&
        (__model.kind === "world" || settings.esp) &&
        Boolean(settings[__model.enabled_key]),
      model_id === "survivor" && health === "Downed" && settings.downed_indicator
        ? settings.downed_survivor_color
        : get_world_color(__model, settings),
      (settings.esp_opacity / 100) *
        preview_opacity(
          settings.esp_preset,
          __meters,
          focused,
          model_id === "killer" || (model_id === "survivor" && health === "Downed" && settings.downed_indicator)
        )
    );

  }, [__meters, __model, focused, health, model_id, settings, status]);

  function select_model(label: string) {

    const __next = __model_order.find((id) => __models[id].label === label);

    if (__next) set_model_id(__next);

  }

  return (

    <section
      className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary"
      data-vd-preview
    >
      <header className="flex h-[70px] shrink-0 items-center justify-between px-6">
        <div>
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">
            Preview</h2>
          <p className="m-0 text-[11px] leading-4 font-medium text-settings-text-secondary">{__model.label} ESP</p>
        </div>
        {on_close ? (
          <motion.button
            aria-label = "Close 3D preview"
            className  = "grid size-7 place-items-center rounded-full text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-white/50"
            onClick    = {on_close}
            type       = "button"
            whileHover = {{ color: "#FFFFFF" }}
          >
            <RiCloseLine className="size-4" />
          </motion.button>
        ) : null}
      </header>
      <div className="relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-[#5B5B5B]" ref={__host_ref}>
        <canvas
          aria-label = "Violence District 3D ESP preview"
          className  = "block size-full cursor-grab active:cursor-grabbing"
          ref        = {__canvas_ref}
        />
        <div className="absolute top-3 right-12 z-40">
          {controls ?? (
            <__Select
              disabled_options = {__unavailable_models}
              label            = "Violence District preview model"
              on_change        = {select_model}
              option_reasons   = {__unavailable_reasons}
              options          = {get_preview_model_options()}
              pill
              value={__model.label}
            />
          )}
        </div>
        <motion.button
          aria-label = "Reset preview camera"
          className  = "absolute top-3 right-3 z-40 grid size-8 place-items-center rounded-full border border-settings-border bg-settings-primary text-settings-text-primary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick={() => {

            __scene_ref.current?.reset_camera();
            set_reset_turn((turn) => turn + 1);

          }}
          type="button"
        >
          <motion.span
            animate    = {{ rotate: reset_turn * -360 }}
            className  = "grid size-3.5 place-items-center"
            transition = {{ duration: __reduced_motion ? 0 : 0.42, ease: [0.22, 1, 0.36, 1] }}
          >
            <__Icon class_name="size-3.5" src={__reset_icon} />
          </motion.span>
        </motion.button>
        {!controls ? (
          <div className="absolute bottom-3 left-3 z-30 flex items-center gap-1">
            {model_id === "survivor" ? (
              <motion.button
                aria-label = "Preview health"
                className  = "rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60"
                onClick={() =>
                  set_health(health === "Healthy" ? "Injured" : health === "Injured" ? "Downed" : "Healthy")
                }
                type       = "button"
                whileHover = {{ color: "#FFFFFF" }}
              >
                <__RollingText value={health} />
              </motion.button>
            ) : null}
            <motion.button
              aria-label = "Preview distance"
              className  = "rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60"
              onClick    = {() => set_far(!far)}
              type       = "button"
              whileHover = {{ color: "#FFFFFF" }}
            >
              <__RollingText value={far ? "Far" : "Near"} />
            </motion.button>
            {settings.esp_preset === "focus" ? (
              <motion.button
                aria-label   = "Preview focus"
                aria-pressed = {focused}
                className    = "rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60"
                onClick      = {() => set_focused(!focused)}
                type         = "button"
                whileHover   = {{ color: "#FFFFFF" }}
              >
                <__RollingText value={focused ? "Focused" : "Unfocused"} />
              </motion.button>
            ) : null}
          </div>
        ) : null}
        {status === "ready" && projection && __model.kind === "player" ? (
          <__PlayerHud
            health     = {health}
            model      = {{ ...__model, distance: __meters / 0.28 }}
            projection = {projection}
            settings   = {settings}
          />
        ) : null}
        {status === "ready" && projection && __detailed && __model.kind === "world" ? (
          <__WorldHud model={{ ...__model, distance: __meters / 0.28 }} projection={projection} settings={settings} />
        ) : null}
        {status === "ready" && projection && !__detailed ? (
          <__VdPreviewHud
            box      = {projection.box}
            focused  = {focused}
            health   = {health}
            id       = {model_id}
            label    = {__model.label}
            meters   = {__meters}
            settings = {settings}
          />
        ) : null}
        {status !== "ready" ? (
          <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
            <p className="m-0 max-w-[210px] text-[11px] font-medium leading-5 text-white/54">
              {status === "loading" ? "Loading model" : "Model unavailable"}
            </p>
          </div>
        ) : null}
      </div>
    </section>

  );

}
