interface __toggle_props {
  checked: boolean;
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (checked: boolean) => void;
}

/**begin __toggle */
export function __Toggle({ checked, disabled = false, label, note, on_change }: __toggle_props) {

  return (

    <label className="flex min-h-[62px] cursor-pointer items-center justify-between gap-[18px] border-t border-white/[0.055] px-4 first:border-t-0">
      <span className="grid gap-[3px]">
        <span className="text-[13px] font-medium text-[#dededf]">{label}</span>
        {note ? <span className="max-w-[420px] text-[11px] leading-[1.45] text-[#89898b]">{note}</span> : null}
      </span>
      <input
        aria-label={label}
        checked={checked}
        className="peer sr-only"
        disabled={disabled}
        onChange={(event) => on_change(event.currentTarget.checked)}
        type="checkbox"
      />
      <span aria-hidden="true" className="flex h-[22px] w-10 shrink-0 items-center rounded-full border border-white/[0.08] bg-[#444446] p-0.5 peer-checked:justify-end peer-checked:border-[#0fc6a0] peer-checked:bg-[#10c7a0]">
        <span className="size-4 rounded-full bg-[#f7f7f7] shadow-[0_2px_5px_rgba(0,0,0,0.4)]" />
      </span>
    </label>

  );

}
