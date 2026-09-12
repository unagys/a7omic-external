import type { settings_patch } from "./__settings_state";
import type { universal_settings } from "./__universal";

export type universal_preset_group = "aiming" | "performance" | "visuals";

export type universal_preset = {

  description: string;
  label: string;
  patch: settings_patch;

};

export const __universal_presets = {

  aiming: {

    balanced: {

      description: "Direct response with stable target switching.",
      label: "Balanced",
      patch: {

        universal: {

          combat_v2: {

            aimbot: {

              output: {

                mode: "camera_smooth",
                sensitivity: 1,
                smoothing: {

                  max_angular_acceleration_degrees_per_second_squared: 6_000,
                  max_angular_rate_degrees_per_second: 720,
                  method: "exponential",
                  response_x_ms: 90,
                  response_y_ms: 110,

                },

              },
              targeting: {

                prediction: { enabled: false },
                sticky: true,
                switch_dwell_ms: 75,
                switch_margin: 0.12,

              },

            },
            runtime_mode: "v2",

          },

        },

      },

    },
    blatant: {

      description: "Instant aim, unrestricted targeting, and immediate combat response.",
      label: "Blatant",
      patch: {

        universal: {

          combat_v2: {

            aimbot: {

              output: {

                mode: "camera_snap",
                sensitivity: 1,
                smoothing: {

                  max_angular_acceleration_degrees_per_second_squared: 30_000,
                  max_angular_rate_degrees_per_second: 2_880,
                  method: "snap",
                  response_x_ms: 1,
                  response_y_ms: 1,

                },

              },
              targeting: {

                fov: { gate_enabled: false },
                range: 10_000,
                render_bots: true,
                sticky: false,
                switch_dwell_ms: 0,
                switch_margin: 0,
                wallcheck: false,

              },

            },
            runtime_mode: "v2",
            silent: {

              targeting: {

                fov: { gate_enabled: false },
                range: 10_000,
                render_bots: true,
                sticky: false,
                switch_dwell_ms: 0,
                switch_margin: 0,
                wallcheck: false,

              },

            },
            trigger: {

              cooldown_ms: 0,
              delay_max_ms: 0,
              delay_min_ms: 0,
              delay_mode: "fixed",
              fire_chance: 100,
              release_ms: 0,
              targeting: {

                fov: { gate_enabled: false },
                range: 10_000,
                render_bots: true,
                sticky: false,
                wallcheck: false,

              },

            },

          },

        },

      },

    },
    smooth: {

      description: "Slower response with stronger target retention.",
      label: "Smooth",
      patch: {

        universal: {

          combat_v2: {

            aimbot: {

              output: {

                mode: "camera_smooth",
                sensitivity: 0.72,
                smoothing: {

                  max_angular_acceleration_degrees_per_second_squared: 3_600,
                  max_angular_rate_degrees_per_second: 480,
                  method: "exponential",
                  response_x_ms: 135,
                  response_y_ms: 155,

                },

              },
              targeting: {

                prediction: { enabled: false },
                sticky: true,
                switch_dwell_ms: 130,
                switch_margin: 0.2,

              },

            },
            runtime_mode: "v2",

          },

        },

      },

    },

  },
  performance: {

    balanced: {

      description: "Standard player detail at the default tracking distance.",
      label: "Balanced",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            distance: true,
            health_bar: true,
            max_distance: 1_000,
            skeleton: false,
            tracers: false,
            weapons: false,

          },

        },

      },

    },
    efficiency: {

      description: "Lighter player detail and a shorter tracking range.",
      label: "Efficiency",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            distance: true,
            health_bar: false,
            max_distance: 600,
            skeleton: false,
            tracers: false,
            weapons: false,

          },

        },

      },

    },
    maximum: {

      description: "Full player detail and the longest supported tracking range.",
      label: "Maximum",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            distance: true,
            health_bar: true,
            max_distance: 2_000,
            skeleton: true,
            tracers: true,
            weapons: true,

          },

        },

      },

    },

  },
  visuals: {

    full: {

      description: "All supported player ESP details.",
      label: "Full",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            display_name: true,
            distance: true,
            enabled: true,
            health_bar: true,
            health_text: true,
            name: true,
            skeleton: true,
            tracers: true,
            weapons: true,

          },

        },

      },

    },
    minimal: {

      description: "Names and boxes without extra player detail.",
      label: "Minimal",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            display_name: false,
            distance: false,
            enabled: true,
            health_bar: false,
            health_text: false,
            name: true,
            skeleton: false,
            tracers: false,
            weapons: false,

          },

        },

      },

    },
    standard: {

      description: "Core player identity, distance, and health detail.",
      label: "Standard",
      patch: {

        universal: {

          esp: {

            box_enabled: true,
            display_name: false,
            distance: true,
            enabled: true,
            health_bar: true,
            health_text: false,
            name: true,
            skeleton: false,
            tracers: false,
            weapons: false,

          },

        },

      },

    },

  },

} as const satisfies Record<universal_preset_group, Record<string, universal_preset>>;

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function matches_patch(value: unknown, patch: unknown): boolean {

  if (!is_object(patch)) return Object.is(value, patch);
  if (!is_object(value)) return false;

  return Object.entries(patch).every(([key, child]) => matches_patch(value[key], child));

}

/**begin active universal preset */
export function active_universal_preset(group: universal_preset_group, settings: universal_settings) {

  const presets = __universal_presets[group];

  return Object.entries(presets).find(([, preset]) => matches_patch(
    { universal: settings },
    preset.patch,
  ))?.[0] ?? "custom";

}
