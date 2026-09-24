import type { ReactNode } from "react";

import { __SettingsToggle } from "../settings/__settings_row";

interface __toggle_props {
  accessory?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (checked: boolean) => void;
}

/**begin __toggle */
export function __Toggle({ accessory, checked, disabled = false, label, note, on_change }: __toggle_props) {

  return (

    <div className="flex min-h-[62px] items-center justify-between gap-[18px] border-t border-white/[0.055] px-4 first:border-t-0">
      <span className="grid gap-[3px]">
        <span className="text-[13px] font-medium text-[#dededf]">{label}</span>
        {note ? <span className="max-w-[420px] text-[11px] leading-[1.45] text-[#89898b]">{note}</span> : null}
      </span>
      <span className="flex shrink-0 items-center gap-2" data-slot="toggle-controls">
        {accessory}
        <__SettingsToggle checked={checked} disabled={disabled} label={label} on_change={on_change} />
      </span>
    </div>

  );

}
