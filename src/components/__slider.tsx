interface __slider_props {
  label: string;
  max: number;
  min: number;
  on_change: (value: number) => void;
  step?: number;
  suffix?: string;
  value: number;
}

/**begin __slider */
export function __Slider({ label, max, min, on_change, step = 1, suffix = "", value }: __slider_props) {

  return (

    <label className="flex min-h-[58px] flex-col justify-center gap-2 border-t border-[#2a2d35] px-4 py-2 first:border-t-0">
      <span className="flex justify-between">
        <span className="text-xs font-medium text-text-primary">{label}</span>
        <output className="text-[10px] tabular-nums text-text-tertiary">{value.toFixed(step < 1 ? 1 : 0)}{suffix}</output>
      </span>
      <input
        className="h-1 w-full cursor-pointer accent-blue-500"
        max={max}
        min={min}
        onChange={(event) => on_change(event.currentTarget.valueAsNumber)}
        step={step}
        type="range"
        value={value}
      />
    </label>

  );

}
