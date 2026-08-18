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

    <label className="flex min-h-[54px] cursor-pointer items-center justify-between gap-[18px] border-t border-[#2a2d35] px-4 first:border-t-0">
      <span className="grid gap-[3px]">
        <span className="text-xs font-medium text-text-primary">{label}</span>
        {note ? <span className="max-w-[380px] text-[10px] leading-[1.45] text-text-tertiary">{note}</span> : null}
      </span>
      <input
        aria-label={label}
        checked={checked}
        className="peer sr-only"
        disabled={disabled}
        onChange={(event) => on_change(event.currentTarget.checked)}
        type="checkbox"
      />
      <span aria-hidden="true" className="flex h-6 w-10 shrink-0 items-center rounded-full border border-border-button-default bg-background-tertiary-default p-0.5 peer-checked:justify-end peer-checked:border-blue-400 peer-checked:bg-blue-500">
        <span className="size-[18px] rounded-full bg-white shadow-[0_2px_5px_rgba(0,0,0,0.38)]" />
      </span>
    </label>

  );

}
