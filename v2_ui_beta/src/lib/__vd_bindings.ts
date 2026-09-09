export type vd_binding = {

  key: number;
  mode: "prompt" | "press" | "hold" | "timed";
  hold_ms: number;

};

export const __vd_action_labels = {

  repair: "Generator Repair",
  heal: "Heal Teammate",
  self_heal: "Self Heal / Recover",
  rescue: "Unhook Teammate",
  self_rescue: "Self Unhook",
  pallet: "Drop Pallet",
  vault: "Vault / Slide",
  gate: "Open Exit Gate",
  carry: "Carry Survivor",
  hook: "Hook Survivor",
  kick: "Kick Generator",
  break_pallet: "Break Pallet",
  wiggle: "Wiggle",
  lunge: "Lunge",

} as const;

export type vd_action = keyof typeof __vd_action_labels;
export type vd_bindings = Record<vd_action, vd_binding>;

export const __vd_binding_defaults: vd_bindings = {

  repair: { key: 0, mode: "prompt", hold_ms: 500 },
  heal: { key: 0, mode: "prompt", hold_ms: 500 },
  self_heal: { key: 0, mode: "prompt", hold_ms: 500 },
  rescue: { key: 0, mode: "prompt", hold_ms: 500 },
  self_rescue: { key: 0, mode: "prompt", hold_ms: 500 },
  pallet: { key: 0, mode: "prompt", hold_ms: 500 },
  vault: { key: 0, mode: "prompt", hold_ms: 500 },
  gate: { key: 0, mode: "prompt", hold_ms: 500 },
  carry: { key: 0, mode: "prompt", hold_ms: 500 },
  hook: { key: 0, mode: "prompt", hold_ms: 500 },
  kick: { key: 0, mode: "prompt", hold_ms: 500 },
  break_pallet: { key: 0, mode: "prompt", hold_ms: 500 },
  wiggle: { key: 0, mode: "prompt", hold_ms: 500 },
  lunge: { key: 0, mode: "prompt", hold_ms: 500 },

};
