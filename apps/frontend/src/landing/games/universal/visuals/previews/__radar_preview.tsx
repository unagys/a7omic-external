import { useEffect, useMemo, useRef, useState } from "react";

import __builderman_avatar from "../../../../../../public/__mock_builderman.png";
import __nova_avatar from "../../../../../../public/__mock_nova.png";
import __sirius_avatar from "../../../../../../public/__mock_sirius.png";
import { __radar_surface_controls as RadarSurfaceControls } from "../../../../../components/controls/__radar_surface_controls";
import { draw_radar, type radar_resources } from "../../../../../lib/__radar_canvas";
import { load_radar_icons } from "../../../../../lib/__radar_resources";
import type { radar_actor, radar_layer, radar_packet, vd_radar_settings } from "../../../../../lib/__vd_radar";

type props = {
  settings: vd_radar_settings;
};

function actor(
  id: string,
  name: string,
  role: radar_actor["role"],
  position: radar_actor["position"],
  forward: [number, number],
  now: number
): radar_actor {

  return {
    bones: [],
    forward,
    generation: 1,
    head: null,
    id,
    item: null,
    life: "alive",
    name,
    position,
    role,
    sampled_at_ms: now,
    source: "feed",
    status: null,
    user_id: id
  };

}

const __universal_layers: readonly radar_layer[] = ["players"];
const __avatar_sources = [

  ["player-a", __builderman_avatar],
  ["player-b", __nova_avatar],
  ["player-c", __sirius_avatar]

] as const;

function packet(settings: vd_radar_settings, now: number): radar_packet {

  const __local = actor("local", "You", "survivor", [0, 0, 0], [0, -1], now);
  const __actors = [

    actor("player-a", "Player 1", "survivor", [52, 0, -58], [-0.7, 0.7], now),
    actor("player-b", "Player 2", "survivor", [-44, 0, -32], [0.8, 0.2], now),
    actor("player-c", "Player 3", "survivor", [30, 0, 72], [-0.4, -0.8], now)

  ];

  return {
    frame: {
      actors: __actors,
      camera_forward: [0.28, -0.96],
      dropped_requests: 0,
      epoch: 1,
      floor_y: 0,
      geometry_age_ms: null,
      geometry_cache_key: "",
      geometry_cached: false,
      geometry_revision: 0,
      levels: [0],
      local: __local,
      map_key: "preview",
      note: "",
      objectives: [],
      sampled_at_ms: now,
      sequence: 1,
      specials: []
    },
    metrics: null,
    refresh_hz: null,
    settings: { ...settings, enabled: true, terrain: false },
    window: { capture: { affinity: 0, applied: false, error: null, requested: false }, error: null, visible: true }
  };

}

/**begin universal radar preview */
export function __universal_radar_preview({ settings }: props) {

  const __canvas                 = useRef<HTMLCanvasElement>(null);
  const [__avatars, set_avatars] = useState<ReadonlyMap<string, HTMLImageElement>>(() => new Map());
  const __settings               = useMemo(() => ({ ...settings, enabled: true, terrain: false }), [settings]);

  useEffect(() => {

    const __element = __canvas.current;
    if (!__element || typeof Path2D === "undefined") return;
    let __frame  = 0;
    let __active = true;
    const __resources: radar_resources = {

      avatar_stroke: false,
      avatars: new Map(Array.from(__avatars, ([id, avatar]) => [id, avatar as unknown as ImageBitmap])),
      icons: {}

    };

    function draw() {

      __frame = 0;
      const __now = Date.now();

      draw_radar(__element!, packet(__settings, __now), null, __now, __resources);

    }

    function schedule() {

      if (!__frame) __frame = window.requestAnimationFrame(draw);

    }

    schedule();
    void load_radar_icons().then((icons) => {

      if (!__active) return;
      __resources.icons = icons;
      schedule();

    });
    const __observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(schedule);

    __observer?.observe(__element);
    window.addEventListener("resize", schedule);
    return () => {

      __active = false;
      if (__frame) window.cancelAnimationFrame(__frame);
      __observer?.disconnect();
      window.removeEventListener("resize", schedule);

    };

  }, [__avatars, __settings]);

  return (

    <section
      className    = "flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary"
      data-enabled = {settings.enabled}
      data-radar-preview
    >
      <header className="flex h-[70px] shrink-0 items-center justify-between gap-3 px-6">
        <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">
          Preview</h2>
        <span className="rounded-full bg-settings-secondary px-2.5 py-1 text-[12px] leading-4 font-medium text-settings-text-secondary">
          {Math.round(settings.range)} studs</span>
      </header>
      <div className="relative mx-3 mb-3 flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-2xl bg-settings-secondary p-3">
        <div className="relative aspect-square w-full max-w-[280px]">
          {__avatar_sources.map(([id, source]) => (
            <img
              alt         = ""
              aria-hidden = "true"
              className   = "hidden"
              key         = {id}
              onLoad={({ currentTarget }) =>
                set_avatars((current) => {

                  if (current.get(id) === currentTarget) return current;
                  const __next = new Map(current);

                  __next.set(id, currentTarget);
                  return __next;

                })
              }
              src={source}
            />
          ))}
          <canvas
            aria-label = "Universal radar preview"
            className  = "ml-[44px] block h-full w-[calc(100%-88px)]"
            ref        = {__canvas}
            role       = "img"
          />
          <RadarSurfaceControls
            canvas_height = {280}
            canvas_width  = {192}
            layers        = {__universal_layers}
            settings      = {__settings}
          />
        </div>
      </div>
    </section>

  );

}
