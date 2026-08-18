import { useEffect, useState } from "react";

const __key_names: Readonly<Record<number, string>> = {
  1: "LMB",
  2: "RMB",
  4: "MMB",
  5: "Mouse 4",
  6: "Mouse 5",
  9: "Tab",
  16: "Shift",
  17: "Ctrl",
  18: "Alt",
  27: "Escape",
  32: "Space",
};

function get_key_name(key: number) {

  return __key_names[key] ?? (key >= 65 && key <= 90 ? String.fromCharCode(key) : `Key ${key}`);

}

interface __keybind_props {
  label: string;
  on_change: (value: number) => void;
  value: number;
}

/**begin __keybind */
export function __Keybind({ label, on_change, value }: __keybind_props) {

  const [waiting, set_waiting] = useState(false);

  useEffect(() => {

    if (!waiting) {
      return;
    }

    const handle_key = (event: KeyboardEvent) => {

      event.preventDefault();
      if (event.key === "Escape") {
        set_waiting(false);
        return;
      }

      on_change(event.keyCode);
      set_waiting(false);

    };

    const handle_mouse = (event: MouseEvent) => {

      event.preventDefault();
      const keys = [1, 4, 2, 5, 6] as const;
      const key  = keys[event.button];
      if (key !== undefined) {
        on_change(key);
        set_waiting(false);
      }

    };

    window.addEventListener("keydown", handle_key, true);
    window.addEventListener("mousedown", handle_mouse, true);

    return () => {

      window.removeEventListener("keydown", handle_key, true);
      window.removeEventListener("mousedown", handle_mouse, true);

    };

  }, [on_change, waiting]);

  return (

    <div className="flex min-h-[54px] items-center justify-between gap-[18px] border-t border-[#2a2d35] px-4 first:border-t-0">
      <span className="text-xs font-medium text-text-primary">{label}</span>
      <button
        className={`min-h-9 min-w-24 cursor-pointer rounded-xl border bg-background-tertiary-default px-3 py-1 text-[11px] ${waiting ? "border-amber-500/60 text-amber-300" : "border-border-button-default text-text-primary"}`}
        onClick={() => set_waiting(true)}
        type="button"
      >
        {waiting ? "Press a key..." : get_key_name(value)}
      </button>
    </div>

  );

}
