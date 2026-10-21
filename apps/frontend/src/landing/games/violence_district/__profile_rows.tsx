import { motion, useReducedMotion } from "motion/react";
import type { ReactNode } from "react";

import {
  __settings_button as __Button,
  __settings_color_picker as __ColorPicker,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import { __settings_row as __Row } from "../../../components/layout/__settings_frame";
import { __icon as __Icon } from "../../../components/icons/__icon";
import { get_icon } from "../../../lib/icons/__services";

const __revert_icon = get_icon("arrow-rotate-counter-clockwise");

type toggle_row_props = {
  checked: boolean;
  children?: ReactNode;
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (checked: boolean) => void;
  runtime_required?: boolean;
  runtime_ready?: boolean;
  tooltip?: string;
};

type slider_row_props = {
  disabled?: boolean;
  label: string;
  max: number;
  min: number;
  note?: string;
  on_change: (value: number) => void;
  on_revert?: () => void;
  step?: number;
  suffix: string;
  value: number;
};

type color_toggle_row_props = toggle_row_props & {
  color_label: string;
  color_value: string;
  on_color_change: (value: string) => void;
};

type select_row_props = {
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (value: string) => void;
  options: readonly string[];
  value: string;
};

type button_row_props = {
  disabled?: boolean;
  label: string;
  note?: string;
  on_click?: () => void;
  tone?: "danger" | "default";
};

/**begin toggle_row */
export function __toggle_row({
  checked,
  children,
  disabled = false,
  label,
  note,
  on_change,
  runtime_ready = true,
  runtime_required = false,
  tooltip
}: toggle_row_props) {

  const __runtime_unavailable = runtime_required && !runtime_ready;
  const __disabled            = disabled || __runtime_unavailable;

  return (

    <__Row {...(note ? { description: note } : {})} {...(tooltip ? { tooltip } : {})} label={label}>
      <div className="flex items-center justify-end gap-2">
        {children}
        <__Toggle
          checked   = {checked}
          disabled  = {__disabled}
          label     = {`Violence District ${label}`}
          on_change = {__disabled ? () => undefined : on_change}
        />
      </div>
    </__Row>

  );

}

/**begin color_toggle_row */
export function __color_toggle_row({
  checked,
  color_label,
  color_value,
  disabled = false,
  label,
  note,
  on_change,
  on_color_change
}: color_toggle_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2">
          <__ColorPicker
            disabled  = {disabled}
            label     = {`Violence District ${color_label}`}
            on_change = {disabled ? () => undefined : on_color_change}
            swatch_only
            value={color_value}
          />
          <__Toggle
            checked   = {checked}
            disabled  = {disabled}
            label     = {`Violence District ${label}`}
            on_change = {disabled ? () => undefined : on_change}
          />
        </div>
      </div>
    </__Row>

  );

}

/**begin slider_row */
export function __slider_row({
  disabled = false,
  label,
  max,
  min,
  note,
  on_change,
  on_revert,
  step = 1,
  suffix,
  value
}: slider_row_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        {on_revert ? (
          <motion.button
            aria-label = {`Revert ${label} to default`}
            className  = "grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg border border-settings-border bg-settings-primary text-settings-text-secondary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7]"
            disabled   = {disabled}
            onClick    = {on_revert}
            title      = "Revert"
            transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
            type       = "button"
            whileTap   = {{ scale: __reduced_motion ? 1 : 0.94 }}
          >
            <__Icon class_name="size-4" src={__revert_icon} />
          </motion.button>
        ) : null}
        <__Slider
          disabled  = {disabled}
          label     = {`Violence District ${label}`}
          max       = {max}
          min       = {min}
          on_change = {disabled ? () => undefined : on_change}
          step      = {step}
          suffix    = {suffix}
          value     = {value}
        />
      </div>
    </__Row>

  );

}

/**begin select_row */
export function __select_row({ disabled = false, label, note, on_change, options, value }: select_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Select
          disabled  = {disabled}
          label     = {`Violence District ${label}`}
          on_change = {disabled ? () => undefined : on_change}
          options   = {options}
          value     = {value}
        />
      </div>
    </__Row>

  );

}

/**begin button_row */
export function __button_row({ disabled = true, label, note, on_click, tone = "default" }: button_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Button {...(!disabled && on_click ? { on_click } : {})} disabled={disabled} label={label} tone={tone} />
      </div>
    </__Row>

  );

}
