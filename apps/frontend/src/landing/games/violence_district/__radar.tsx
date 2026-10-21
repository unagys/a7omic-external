import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { RiRefreshLine } from "@remixicon/react";

import {
  __settings_select as __SettingsSelect,
  __settings_slider as __SettingsSlider,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __SettingsCard,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingsRow
} from "../../../components/layout/__settings_frame";
import { invoke_backend } from "../../../lib/bridge/__bridge";
import { __radar_defaults, assign_layer, type radar_layer, type vd_radar_settings } from "../../../lib/__vd_radar";

type props = {
  value: vd_radar_settings;
  on_change: (patch: Partial<vd_radar_settings>) => void;
};

type roster_player = { user_id: number | null; name: string; display_name: string };
const __layers     = ["players", "generators", "pallets", "windows", "gates", "specials"] as const;
const __layer_names = {

  players: "Players",
  generators: "Generators",
  pallets: "Pallets",
  windows: "Vaults",
  gates: "Exit gates",
  specials: "Specials"

} as const;
const __roles = { all: "Everyone", killer: "Killers", survivor: "Survivors", selected: "Selected players" } as const;
const __objects = {

  generators: "Generators",
  pallets: "Pallets",
  windows: "Vaults",
  gates: "Exit gates",
  hooks: "Hooks",
  hatch: "Hatch",
  specials: "Specials"

} as const;
const __button =
  "rounded-md border border-white/10 px-2.5 py-1.5 text-[11px] text-white/65 hover:text-white focus-visible:outline focus-visible:outline-2 focus-visible:outline-white/60";

/**begin universal radar controls */
export function __universal_radar({ value: raw, on_change }: props) {

  const value                            = { ...__radar_defaults, ...raw };
  const [section, set_section]           = useState("Content");
  const [preset_name, set_preset_name]   = useState("Essentials");
  const [object_layer, set_object_layer] = useState<keyof typeof __objects>("generators");
  const [players, set_players]           = useState<roster_player[]>([]);
  const [loading, set_loading]           = useState(false);
  const mounted                          = useRef(true);
  const request                          = useRef(0);

  useEffect(() => {

    mounted.current = true;
    return () => {

      mounted.current = false;
      request.current++;

    };

  }, []);

  function refresh_players() {

    const version = ++request.current;
    set_loading(true);

    void invoke_backend<{ player_roster?: { players: roster_player[]; status: string } }>("get_v2_home_state")
      .then((state) => {

        if (!mounted.current || request.current !== version) return;
        const roster = state.player_roster;
        if (roster?.status !== "ready" || !Array.isArray(roster.players)) {
          set_players([]);
          return;
        }
        const valid = roster.players.filter((player) => Number.isSafeInteger(player.user_id) && player.user_id! > 0);
        set_players(valid);

      })
      .catch(() => {

        if (mounted.current && request.current === version) set_players([]);

      })
      .finally(() => {

        if (mounted.current && request.current === version) set_loading(false);

      });

  }

  function preset(name: string) {

    if (name === "Chase")
      on_change({
        view: "chase",
        players: true,
        player_filter: "killer",
        objectives: true,
        generators: false,
        pallets: true,
        windows: true,
        gates: false,
        hooks: false,
        hatch: false,
        specials: true,
        standing_only: true
      });
    else if (name === "Objectives")
      on_change({
        players: true,
        player_filter: "all",
        objectives: true,
        generators: true,
        pallets: false,
        windows: false,
        gates: true,
        hooks: false,
        hatch: true,
        specials: false,
        incomplete_only: true
      });
    else
      on_change({
        players: true,
        player_filter: "all",
        objectives: true,
        generators: true,
        pallets: true,
        windows: true,
        gates: true,
        hooks: false,
        hatch: true,
        specials: true,
        incomplete_only: true,
        standing_only: true
      });

  }

  const __saved_player  = value.pinned_player || value.selected_players[0] || "";
  const __player_labels = new Map(
    players.map((player) => [`${player.display_name || player.name} (@${player.name})`, String(player.user_id)])
  );
  const __saved_label   =
    [...__player_labels].find(([, id]) => id === __saved_player)?.[0] ??
    (__saved_player ? `Saved player ${__saved_player}` : "None");
  const __player_options = [

    "None",
    ...__player_labels.keys(),
    ...(__saved_player && ![...__player_labels.values()].includes(__saved_player)
      ? [`Saved player ${__saved_player}`]
      : [])

  ];
  const __object_label = __objects[object_layer];

  function select_player(label: string) {

    const id = label.startsWith("Saved player ") ? label.slice(13) : (__player_labels.get(label) ?? "");
    on_change({
      pinned_player: id,
      selected_players: id ? [id] : [],
      ...(id ? { player_filter: "selected" as const } : {})
    });

  }

  return (

    <__SettingsGroup label="Map Radar">
      <__SettingsCard>
        <__SettingsRow label="Map Radar">
          <__SettingsToggle
            checked   = {value.enabled}
            label     = "Universal Map Radar"
            on_change = {(enabled) => on_change({ enabled })}
          />
        </__SettingsRow>
        <AnimatePresence initial={false}>
          {value.enabled && (
            <motion.div
              initial    = {{ opacity: 0, height: 0 }}
              animate    = {{ opacity: 1, height: "auto" }}
              exit       = {{ opacity: 0, height: 0 }}
              transition = {{ duration: 0.14 }}
              className  = "overflow-hidden"
            >
              <__SettingsRow label="View">
                <__SettingsSelect
                  label     = "VD Radar View"
                  options   = {["Chase", "Explore"]}
                  value     = {value.view === "chase" ? "Chase" : "Explore"}
                  on_change = {(view) => on_change({ view: view === "Explore" ? "explore" : "chase" })}
                />
              </__SettingsRow>
              <__SettingsRow label="Settings">
                <__SettingsSelect
                  label     = "VD Radar Settings"
                  options   = {["Content", "Appearance", "Layout"]}
                  value     = {section}
                  on_change = {set_section}
                />
              </__SettingsRow>
              <div>
                {section === "Content" && (
                  <>
                    <__SettingsRow label="Preset">
                      <__SettingsSelect
                        label   = "VD Radar Preset"
                        options = {["Essentials", "Chase", "Objectives"]}
                        value   = {preset_name}
                        on_change={(name) => {

                          set_preset_name(name);
                          preset(name);

                        }}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Players">
                      <__SettingsToggle
                        checked   = {value.players}
                        label     = "VD Radar Players"
                        on_change = {(players) => on_change({ players })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Show players">
                      <__SettingsSelect
                        label   = "VD Radar Player Filter"
                        options = {Object.values(__roles)}
                        value   = {__roles[value.player_filter]}
                        on_change={(role) =>
                          on_change({
                            player_filter: (Object.keys(__roles) as (keyof typeof __roles)[]).find(
                              (key) => __roles[key] === role
                            )!
                          })
                        }
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Player">
                      <div className="flex items-center justify-end gap-2">
                        <__SettingsSelect
                          disabled  = {loading}
                          label     = "VD Radar Player"
                          options   = {__player_options}
                          value     = {__saved_label}
                          on_change = {select_player}
                        />
                        <button
                          className  = {__button}
                          disabled   = {loading}
                          onClick    = {refresh_players}
                          aria-label = "Refresh radar players"
                        >
                          <RiRefreshLine size={13} />
                        </button>
                      </div>
                    </__SettingsRow>
                    <__SettingsRow label="World objects">
                      <__SettingsToggle
                        checked   = {value.objectives}
                        label     = "VD Radar Objectives"
                        on_change = {(objectives) => on_change({ objectives })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Object">
                      <__SettingsSelect
                        label   = "VD Radar Object"
                        options = {Object.values(__objects)}
                        value   = {__object_label}
                        on_change={(label) =>
                          set_object_layer(
                            (Object.keys(__objects) as (keyof typeof __objects)[]).find(
                              (key) => __objects[key] === label
                            ) ?? "generators"
                          )
                        }
                      />
                    </__SettingsRow>
                    <__SettingsRow label={`Show ${__object_label}`}>
                      <__SettingsToggle
                        checked   = {value[object_layer]}
                        label     = {`VD Radar ${__object_label}`}
                        on_change = {(enabled) => on_change({ [object_layer]: enabled })}
                      />
                    </__SettingsRow>
                    {object_layer === "generators" ? (
                      <__SettingsRow label="Incomplete only">
                        <__SettingsToggle
                          checked   = {value.incomplete_only}
                          label     = "VD Radar Incomplete Only"
                          on_change = {(incomplete_only) => on_change({ incomplete_only })}
                        />
                      </__SettingsRow>
                    ) : null}
                    {object_layer === "pallets" ? (
                      <__SettingsRow label="Standing only">
                        <__SettingsToggle
                          checked   = {value.standing_only}
                          label     = "VD Radar Standing Only"
                          on_change = {(standing_only) => on_change({ standing_only })}
                        />
                      </__SettingsRow>
                    ) : null}
                  </>
                )}
                {section === "Appearance" && (
                  <>
                    <__SettingsRow label="Range">
                      <__SettingsSlider
                        label     = "VD Radar Range"
                        min       = {20}
                        max       = {1000}
                        step      = {10}
                        suffix    = " studs"
                        value     = {value.range}
                        on_change = {(range) => on_change({ range })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Orientation">
                      <__SettingsSelect
                        label   = "VD Radar Orientation"
                        options = {["Camera up", "North up", "Player up"]}
                        value={
                          value.orientation === "camera"
                            ? "Camera up"
                            : value.orientation === "north"
                              ? "North up"
                              : "Player up"
                        }
                        on_change={(orientation) =>
                          on_change({
                            orientation:
                              orientation === "Camera up" ? "camera" : orientation === "Player up" ? "player" : "north"
                          })
                        }
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Player style">
                      <__SettingsSelect
                        label     = "VD Radar Player Style"
                        options   = {["Markers", "Characters"]}
                        value     = {value.style === "markers" ? "Markers" : "Characters"}
                        on_change = {(style) => on_change({ style: style === "Characters" ? "characters" : "markers" })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Names and object details">
                      <__SettingsToggle
                        checked   = {value.names}
                        label     = "VD Radar Names"
                        on_change = {(names) => on_change({ names })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Player distance">
                      <__SettingsToggle
                        checked   = {value.distances}
                        label     = "Universal Radar Distances"
                        on_change = {(distances) => on_change({ distances })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Terrain">
                      <__SettingsToggle
                        checked   = {value.terrain}
                        label     = "VD Radar Terrain"
                        on_change = {(terrain) => on_change({ terrain })}
                      />
                    </__SettingsRow>
                  </>
                )}
                {section === "Layout" && (
                  <>
                    <__SettingsRow label="Interaction">
                      <__SettingsSelect
                        label     = "VD Radar Layout"
                        options   = {["Locked", "Edit"]}
                        value     = {value.locked ? "Locked" : "Edit"}
                        on_change = {(layout) => on_change({ locked: layout === "Locked" })}
                      />
                    </__SettingsRow>
                    <__SettingsRow label="Diameter">
                      <__SettingsSlider
                        label  = "VD Radar Diameter"
                        min    = {142}
                        max    = {1102}
                        step   = {1}
                        suffix = " px"
                        value  = {Math.min(value.width - 88, value.height) - 10}
                        on_change={(diameter) =>
                          on_change({ width: diameter + 98, height: Math.max(280, diameter + 10) })
                        }
                      />
                    </__SettingsRow>
                    {value.quick_layers.map((layer, index) => (
                      <__SettingsRow key={index} label={`Right button ${index + 1}`}>
                        <__SettingsSelect
                          label   = {`VD Radar Quick Slot ${index + 1}`}
                          options = {__layers.map((key) => __layer_names[key])}
                          value   = {__layer_names[layer]}
                          on_change={(name) =>
                            on_change({
                              quick_layers: assign_layer(
                                value.quick_layers,
                                index,
                                __layers.find((key) => __layer_names[key] === name)! as radar_layer
                              )
                            })
                          }
                        />
                      </__SettingsRow>
                    ))}
                    <__SettingsRow label="Capture Protection">
                      <__SettingsToggle
                        checked   = {value.protected}
                        label     = "VD Radar Capture Protection"
                        on_change = {(protected_value) => on_change({ protected: protected_value })}
                      />
                    </__SettingsRow>
                  </>
                )}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </__SettingsCard>
    </__SettingsGroup>

  );

}
