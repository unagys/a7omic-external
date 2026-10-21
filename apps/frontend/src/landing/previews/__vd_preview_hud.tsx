import { __icon as __Icon } from "../../components/icons/__icon";
import { get_icon } from "../../lib/icons/__services";
import type { violence_district_settings } from "../../lib/settings/__store";

type visuals               = violence_district_settings["visuals"];
export type preview_health = "Healthy" | "Injured" | "Downed";

/**begin preview detail */
export function preview_detail(preset: visuals["esp_preset"], meters: number, focused: boolean, urgent: boolean) {

  return urgent || preset === "minimal" || preset === "detailed" || (preset === "contextual" ? meters <= 30 : focused);

}

/**begin preview opacity */
export function preview_opacity(preset: visuals["esp_preset"], meters: number, focused: boolean, urgent: boolean) {

  return urgent || preset === "detailed" ? 1 : preview_detail(preset, meters, focused, false) ? 0.55 : 0.15;

}

/**begin preview health color */
export function preview_health_color(health: preview_health) {

  return health === "Downed" ? "#E66B61" : health === "Injured" ? "#F2C45E" : "#35D7B3";

}

/**begin compact preview hud */
export function __vd_preview_hud({
  box,
  focused,
  health,
  id,
  label,
  meters,
  settings
}: {
  box: { left: number; right: number; top: number };
  focused: boolean;
  health: preview_health;
  id: string;
  label: string;
  meters: number;
  settings: visuals;
}) {

  const __player      = id === "killer" || id === "survivor";
  const __downed      = id === "survivor" && health === "Downed" && settings.downed_indicator;
  const __detail      = preview_detail(settings.esp_preset, meters, focused, id === "killer" || __downed);
  const __enabled     = __player
    ? settings.esp && (id === "killer" ? settings.killer_esp : settings.survivor_esp)
    : Boolean(
        settings[
          (
            {
              generator: "generators",
              pallet: "pallets",
              pallet_dropped: "pallets",
              hook: "hooks",
              exit_gate: "exit_gates",
              window: "windows"
            } as const
          )[id as "generator"]
        ]
      );
  const __color       = __downed
    ? settings.downed_survivor_color
    : __player
      ? id === "killer"
        ? settings.killer_color
        : settings.survivor_color
      : String(
          settings[
            (
              {
                generator: "generator_color",
                pallet: "pallet_color",
                pallet_dropped: "pallet_color",
                hook: "hook_color",
                exit_gate: "exit_gate_color",
                window: "window_color"
              } as const
            )[id as "generator"]
          ]
        );
  const __distance    = __detail && (__player ? settings.player_distance : settings.world_distance);
  const __rail        =
    __detail && ((id === "survivor" && settings.health_bar) || (id === "generator" && settings.generator_progress));
  const __amount      = id === "generator" ? 0.64 : health === "Healthy" ? 1 : health === "Injured" ? 0.5 : 0;
  const __icon        = get_icon(
    (
      {
        killer: "user",
        survivor: __downed ? "broken-heart" : "heart",
        generator: "bolt",
        pallet: "layout-window",
        pallet_dropped: "layout-window",
        hook: "hook",
        exit_gate: "door",
        window: "window"
      } as Record<string, string>
    )[id] ?? "compass-pointer"
  );
  const __avatar      = __player && __detail && (id === "killer" ? settings.killer_avatar : settings.survivor_avatar);
  const __name        =
    !__player || (settings.name && (id === "killer" ? settings.killer_display_name : settings.survivor_display_name));
  const __role        = id === "killer" ? "Killer" : "Survivor";
  const __text        = __downed ? "Downed" : __name ? label : __player && settings.role ? __role : "";
  const __detail_text = [
    __text,
    __player && settings.role && __name && !__downed ? __role : "",
    id === "generator" && settings.generator_progress ? "64%" : "",
    __distance ? `${meters}m` : ""
  ]
    .filter(Boolean)
    .join(" · ");

  if (!__enabled) return null;
  return (

    <div
      aria-label = "Preset ESP preview"
      className  = "pointer-events-none absolute z-20 flex flex-col gap-1 whitespace-nowrap text-[12px] font-medium"
      style={{
        color: __color,
        left: (box.left + box.right) * 0.5,
        top: Math.max(8, box.top - 27),
        transform: "translateX(-50%)",
        opacity: settings.esp_opacity / 100,
        textShadow: settings.text_outline ? "0 1px 2px #000, 0 0 3px #000" : undefined
      }}
    >
      <div className="flex items-center gap-1.5">
        {__avatar ? (
          <span
            aria-label = "Player avatar preview"
            className  = "grid size-5 shrink-0 place-items-center rounded-full bg-white/10"
          >
            <__Icon class_name="size-3" src={get_icon("user")} />
          </span>
        ) : (
          <__Icon class_name="size-3 shrink-0" src={__icon} />
        )}
        {__detail && __detail_text ? <span>{__detail_text}</span> : null}
      </div>
      {__rail ? (
        <div className="h-0.5 w-full min-w-12 bg-black/60">
          <div
            className = "h-full"
            style     = {{ width: `${__amount * 100}%`, backgroundColor: __player ? preview_health_color(health) : __color }}
          />
        </div>
      ) : null}
    </div>

  );

}

/**begin detailed identity preview */
export function __vd_preview_identity({
  box,
  health,
  id,
  meters,
  settings
}: {
  box: { left: number; right: number; top: number; bottom: number; height: number };
  health: preview_health;
  id: "killer" | "survivor";
  meters: number;
  settings: visuals;
}) {

  const __killer   = id === "killer";
  const __avatar   = __killer ? settings.killer_avatar : settings.survivor_avatar;
  const __name     = settings.name && (__killer ? settings.killer_display_name : settings.survivor_display_name);
  const __downed   = !__killer && health === "Downed" && settings.downed_indicator;
  const __label    = __downed ? "Downed" : __name ? (__killer ? "Killer" : "Survivor") : "";
  const __radius   = Math.min(40, Math.max(18, box.height * 0.13));
  const __start    = -1.134464;
  const __end      = 1.134464;
  const __cx       = box.right + 8 - Math.cos(__start) * __radius;
  const __cy       = (box.top + box.bottom) * 0.5;
  const __ratio    = health === "Healthy" ? 1 : health === "Injured" ? 0.5 : 0;
  const __font     = Math.min(24, Math.max(10, settings.text_size));
  const __identity = __avatar || __label || (__killer && settings.player_distance);

  return (

    <div
      className="pointer-events-none absolute inset-0 text-[#E5ECEE]"
      style={{
        opacity: settings.esp_opacity / 100,
        fontSize: __font,
        textShadow: settings.text_outline ? "0 1px 2px #000" : undefined
      }}
    >
      {__identity ? (
        <div
          className="absolute flex items-center gap-1.5 whitespace-nowrap rounded-full bg-[#080D10]/70 px-2 py-1"
          style={{
            left: __killer ? box.right + 12 : (box.left + box.right) * 0.5,
            top: __killer ? box.top + box.height * 0.12 - (__font + 12) * 0.5 : Math.max(4, box.top - __font - 21),
            transform: __killer ? undefined : "translateX(-50%)"
          }}
        >
          {__avatar ? (
            <span
              className = "grid shrink-0 place-items-center rounded-full bg-white/10"
              style     = {{ width: __font + 6, height: __font + 6 }}
            >
              <__Icon class_name="size-3" src={get_icon("user")} />
            </span>
          ) : null}
          {__label ? <span>{__label}</span> : null}
          {__killer && settings.player_distance ? (
            <span className={__avatar || __label ? "ml-1 border-l border-white/20 pl-2" : ""}>{meters}m</span>
          ) : null}
        </div>
      ) : null}
      {!__killer && settings.health_bar ? (
        <svg className="absolute inset-0 size-full overflow-visible">
          {Array.from({ length: 28 }, (_, index) => {

            const from = __start + ((__end - __start) * index) / 28;
            const to   = __start + ((__end - __start) * (index + 1)) / 28;
            const points = {

              x1: __cx + Math.cos(from) * __radius,
              y1: __cy + Math.sin(from) * __radius,
              x2: __cx + Math.cos(to) * __radius,
              y2: __cy + Math.sin(to) * __radius

            };
            return (

              <g key={index}>
                <line {...points} stroke="rgba(7,13,16,.75)" strokeWidth={3.75} />
                {(index + 1) / 28 > 1 - __ratio ? (
                  <line {...points} stroke={preview_health_color(health)} strokeWidth={2.25} />
                ) : null}
              </g>

            );

          })}
        </svg>
      ) : null}
      {!__killer && settings.player_distance ? (
        <span
          className="absolute"
          style={{
            left: __cx + __radius * 0.7,
            top: __cy + Math.sin(__end) * __radius + 5,
            transform: "translateX(-50%)",
            fontSize: (Math.min(14, Math.max(11, box.height * 0.045)) * settings.text_size) / 14
          }}
        >
          {meters}m</span>
      ) : null}
      {settings.role ? (
        <span
          className = "absolute rounded-full bg-black/65 px-2 py-1 text-xs"
          style     = {{ left: (box.left + box.right) * 0.5, top: box.bottom + 8, transform: "translateX(-50%)" }}
        >
          {__killer ? "Killer" : "Survivor"}
        </span>
      ) : null}
    </div>

  );

}
