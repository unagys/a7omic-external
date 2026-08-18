export interface select_option {
  label: string;
  value: number;
}

interface __select_props {
  label: string;
  on_change: (value: number) => void;
  options: readonly select_option[];
  value: number;
}

/**begin __select */
export function __Select({ label, on_change, options, value }: __select_props) {

  return (

    <label className="flex min-h-[54px] items-center justify-between gap-[18px] border-t border-[#2a2d35] px-4 first:border-t-0">
      <span className="text-xs font-medium text-text-primary">{label}</span>
      <select className="min-h-9 min-w-[112px] max-w-[176px] rounded-xl border border-border-button-default bg-background-tertiary-default px-3 py-1 text-[11px] text-text-primary" onChange={(event) => on_change(Number(event.currentTarget.value))} value={value}>
        {options.map((option) => (
          <option key={option.value} value={option.value}>{option.label}</option>
        ))}
      </select>
    </label>

  );

}
