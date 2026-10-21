export type control_shape = "default" | "end" | "middle" | "single" | "start";

/**begin control shape class */
export function control_shape_class(shape: control_shape, fallback: string) {

  if (shape === "single") return "rounded-full";
  if (shape === "start") return "rounded-l-full rounded-r-[10px]";
  if (shape === "middle") return "rounded-md";
  if (shape === "end") return "rounded-l-[10px] rounded-r-full";

  return fallback;

}
